# Native fork app scenario

S-182 uses public process-machine and app-person APIs. It starts typed native
agent fixtures with explicit resume IDs, waits for production program observation,
then clicks the real Fork menu. Exact pane/tab/session/terminal identities,
native argument validation, process/folder proof and independent pings provide
the evidence. Fixtures never implement provider history or daemon persistence.

Keep process setup and proof reading in fixtures.rs, UI identity checks in the
native-fork app-person module, and the story here. New cases must preserve
source identity and use literal fixture argument forms tested by the parser.
