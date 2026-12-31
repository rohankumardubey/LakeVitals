# 0011: Keep configured scanning at the CLI boundary

Status: accepted.

The scan command captures one timestamp, loads each configured table once in
request order and passes its snapshot or source error to the diagnostic
runner. The shared summary supplies counts and finding order for JSON and
the terminal. A failed table or failed check can yield an incomplete report
without losing other results. Define separate exit codes for findings,
incomplete coverage, invalid inputs and fatal failures.

Require an existing output directory and reject destinations overlapping
sources, Delta logs or the input config. Resolve filesystem aliases before
loading tables and recheck before staging and publication. Stage the complete
report in the output directory using the existing tempfile dependency, sync
the file, and publish by rename or no-clobber operation. Overwrite must be
explicit. The code assumes stable directory structure between filesystem
operations.

The [scan reference](../scan.md) documents command syntax and exit codes.
