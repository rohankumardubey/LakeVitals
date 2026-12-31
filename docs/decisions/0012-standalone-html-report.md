# 0012: Render standalone HTML from the shared report

Status: accepted.

Render the same report DTO used for JSON. Coverage counts and finding positions
already belong to the shared summary. The HTML renderer formats their existing
values and links findings to the surrounding evidence at the referenced check.
Rule execution and measurement stay outside rendering.

Use embedded CSS and native links and disclosure elements for offline operation
and keyboard navigation. Escape dynamic strings at the point of insertion.
Fragment links are built from numeric positions and a restrictive content
security policy blocks scripts and external resources.

Scan keeps JSON as its default format. When both formats are selected, validate
distinct destinations and stage both files before publishing either. Publication
is per file, since standard filesystem operations cannot atomically replace two
independent destinations. See the [HTML report guide](../html-report.md) and
[scan reference](../scan.md).
