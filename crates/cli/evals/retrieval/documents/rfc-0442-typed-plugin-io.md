# RFC-0442: Typed Plugin Inputs and Outputs

## Status

Accepted on 3 March 2026. Author: Bartholomew Saint-Arne. Target version: 3.0.

## Problem

Plugins receive all inputs as untyped strings. Each plugin parses its own inputs, and errors appear only at run time, often hours after a workflow was saved.

## Proposal

Each plugin ships a manifest that declares its inputs and outputs using a JSON-schema subset. The server validates inputs when a workflow is saved and again before each call. Outputs are validated after each call, and an invalid output fails the task with error code PLG-422.

## Compatibility

Plugins without a manifest run through a compatibility layer that treats every input as a string. The compatibility layer will remain for at least three minor versions after the first release that implements this RFC.

## Rejected Alternatives

- Protocol buffer schemas: rejected because most plugin authors write scripts, not compiled code.
- Validation only at run time: rejected because it does not catch errors when a workflow is saved.

## Open Questions

Support for union types is deferred to a later RFC.
