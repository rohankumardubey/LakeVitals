use std::{error::Error, io};

use delta_kernel::KernelError;
use delta_kernel::object_store;

use crate::model::{ScanError, ScanErrorKind};

pub(super) fn failure(kind: ScanErrorKind) -> ScanError {
    let message = match kind {
        ScanErrorKind::AccessDenied => "Local Delta metadata access was denied",
        ScanErrorKind::NotFound => "The requested local table path does not exist",
        ScanErrorKind::InvalidTable => "The local Delta metadata is missing, invalid or incomplete",
        ScanErrorKind::UnsupportedFeature => {
            "This reader supports Parquet Delta tables with reader version 1 and writer version 1 or 2, without column mapping or deletion vectors"
        }
        ScanErrorKind::Io => "The local Delta metadata could not be read",
    };
    ScanError {
        kind,
        message: message.into(),
    }
}

pub(super) fn from_io(error: io::Error) -> ScanError {
    failure(match error.kind() {
        io::ErrorKind::PermissionDenied => ScanErrorKind::AccessDenied,
        io::ErrorKind::NotFound => ScanErrorKind::NotFound,
        _ => ScanErrorKind::Io,
    })
}

pub(super) fn from_kernel(error: KernelError) -> ScanError {
    let kind = match error {
        KernelError::Backtraced { source, .. } => return from_kernel(*source),
        KernelError::IOError(error) => return from_io(error),
        KernelError::ObjectStore(error) => {
            // Kernel's ObjectStore variant does not expose the wrapped error via
            // Error::source, so start traversal at the object-store error itself.
            source_error_kind(&error).unwrap_or(ScanErrorKind::Io)
        }
        KernelError::JoinFailure(_) | KernelError::InternalError(_) => ScanErrorKind::Io,
        KernelError::Unsupported(_) => ScanErrorKind::UnsupportedFeature,
        KernelError::GenericError { source } => {
            source_error_kind(source.as_ref()).unwrap_or(ScanErrorKind::Io)
        }
        _ => ScanErrorKind::InvalidTable,
    };
    // Do not forward upstream debug strings, paths, table comments or backtraces.
    failure(kind)
}

fn source_error_kind(mut error: &(dyn Error + 'static)) -> Option<ScanErrorKind> {
    loop {
        if let Some(error) = error.downcast_ref::<io::Error>() {
            match error.kind() {
                io::ErrorKind::PermissionDenied => return Some(ScanErrorKind::AccessDenied),
                io::ErrorKind::NotFound => return Some(ScanErrorKind::InvalidTable),
                _ => {}
            }
        }
        if matches!(
            error.downcast_ref::<object_store::Error>(),
            Some(object_store::Error::PermissionDenied { .. })
        ) {
            return Some(ScanErrorKind::AccessDenied);
        }
        if matches!(
            error.downcast_ref::<object_store::Error>(),
            Some(object_store::Error::NotFound { .. })
        ) {
            return Some(ScanErrorKind::InvalidTable);
        }
        error = error.source()?;
    }
}

#[cfg(test)]
mod tests {
    use std::{backtrace::Backtrace, fmt};

    use super::*;

    #[test]
    fn permission_errors_are_distinct_and_diagnostics_are_sanitized() {
        let upstream = io::Error::new(
            io::ErrorKind::PermissionDenied,
            "private/table token=secret",
        );
        let error = from_kernel(KernelError::IOError(upstream));
        assert_eq!(error.kind, ScanErrorKind::AccessDenied);
        assert!(!error.message.contains("private"));
        assert!(!error.message.contains("secret"));
    }

    #[test]
    fn nested_source_classification_drops_debug_payloads_and_backtraces() {
        #[derive(Debug)]
        struct Upstream(io::Error);

        impl fmt::Display for Upstream {
            fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("synthetic private upstream context")
            }
        }

        impl Error for Upstream {
            fn source(&self) -> Option<&(dyn Error + 'static)> {
                Some(&self.0)
            }
        }

        let upstream = KernelError::Backtraced {
            source: Box::new(KernelError::GenericError {
                source: Box::new(Upstream(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "https://example.invalid/?token=synthetic-fixture\x1b[31m",
                ))),
            }),
            backtrace: Box::new(Backtrace::force_capture()),
        };
        let error = from_kernel(upstream);
        assert_eq!(error.kind, ScanErrorKind::AccessDenied);
        assert_eq!(
            error.to_string(),
            "AccessDenied: Local Delta metadata access was denied"
        );
        assert!(error.source().is_none());
    }
}
