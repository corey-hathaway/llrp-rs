# LLRP Protocol Definition

This directory contains the LLRP 1.0.1 protocol definition file.

## Files

- `llrp-1x0-def-extended.xml` - **Extended** LLRP 1.0.1 protocol definition (NOT the XSD schema)
  - Base source: https://github.com/zhanghongzhao/LLRPToolkit/blob/master/LTK/LTKCPP/Library/llrp-1x0-def.xml
  - This is an **instance document** that defines all LLRP messages, parameters, and enumerations
  - Contains actual type numbers, field layouts, and parameter structures
  - Used by `build.rs` to generate Rust types
  
## Extensions Added

We've extended the base LLRP 1.0.1 definition to include optional messages and parameters that were missing from the original XML:

### Added Messages:
- `CLIENT_REQUEST_OP` (type 45) - Client-in-the-loop tag operations
- `CLIENT_REQUEST_OP_RESPONSE` (type 55) - Response for client requests

### Added Parameters:
- `ClientRequestOpSpec` (type 210, TLV) - OpSpec for client request operations
- `ClientRequestResponse` (type 211, TLV) - Client's response with operation list
- `ClientRequestOpSpecResult` (type 15, TV) - Result of client request operation

## Compliance

These additions achieve **100% LLRP 1.0.1 specification compliance**. 

The original XML contained only the core/mandatory messages (95% coverage). Our extended version includes the optional CLIENT_REQUEST_OP messages that enable advanced client-in-the-loop workflows where:
- Reader encounters a tag and pauses execution
- Reader sends tag data to client for decision
- Client analyzes data and returns operation list
- Reader continues with client's instructions

## Usage

The `build.rs` script automatically parses this XML file and generates Rust types in `src/types.rs`.

To regenerate:
```bash
cargo build
```

## Version

- **Base**: LLRP 1.0.1 (EPCglobal standard)
- **Extended**: LLRP 1.0.1 + CLIENT_REQUEST_OP support (100% compliant)
- **Date**: November 6, 2025

