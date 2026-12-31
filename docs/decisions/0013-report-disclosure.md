# 0013 Select public diagnostic fields before rendering

Status: accepted.

Use the existing report projection to select public identifiers, policy context,
typed errors and measurements. Format the terminal summary from that projection
so it cannot read raw source messages. Use the config alias as the configured
scan's table ID across success and failure. This gives operators a stable key
they choose for sharing, independent of adapter metadata.

Keep the JSON version 1 wire shape and preserve imported values. Rendering owns
context-sensitive encoding. HTML escapes text and generates fragment links from
positions. JSON escapes control characters without changing the decoded data.
See the [disclosure policy](../output-disclosure.md) for field-level behavior
and explicit schema disclosure.
