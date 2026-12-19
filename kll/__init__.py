"""KLL — thin Potassium capture client + MCP for luaulifter.

Design-phase skeleton. The SDK-free core (permissions, telemetry, read-only
extension-point detection) is buildable and tested on any OS; the real capture
path is Windows-box-dependent, server-supplied, and intentionally not shipped
here (see SECURITY.md).
"""
__version__ = "0.0.1"
