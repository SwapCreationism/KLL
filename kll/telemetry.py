"""Redaction + error-report shaping for the KLL debug channel.

Redaction happens AT THE SOURCE — on the user's machine, before anything leaves
it. Debug reports carry cause-codes, a redacted stack *shape* and sanitised layer
hashes; never a raw capture, a key, an HWID or a cookie.

See ../SECURITY.md.
"""
import re

# Order matters: specific labelled/prefixed patterns first, then the broad
# long-hex sweep.
_RULES = [
    # Roblox auth cookie
    (re.compile(r"(?i)\.ROBLOSECURITY\s*=\s*\S+"), ".ROBLOSECURITY=<REDACTED>"),
    # executor HWID (prefix + any hex tail, shorter than the 32-char sweep)
    (re.compile(r"(?i)LSB-HWID-[A-F0-9]+"), "<REDACTED_HWID>"),
    # labelled secrets: key/token/secret/cookie/hwid = value  (word-bounded)
    (re.compile(
        r"(?i)\b(script_?key|api_?key|hwid|token|secret|cookie|auth)\b\s*[=:]\s*"
        r"[\"']?[^\s\"',}]+"),
     r"\1=<REDACTED>"),
    # long hex: sha256 / keys / ids
    (re.compile(r"(?i)\b[a-f0-9]{32,}\b"), "<REDACTED_HEX>"),
]


def redact(text: str) -> str:
    """Strip identity/secret material from a string, leaving ordinary text."""
    if not text:
        return text
    out = text
    for pattern, repl in _RULES:
        out = pattern.sub(repl, out)
    return out


def build_error_report(stage, cause_code, stack, layer_hashes):
    """Shape a debug report with only the agreed non-identifying fields.

    No raw capture is ever included; the stack is reduced to a redacted shape.
    """
    return {
        "stage": stage,
        "cause_code": cause_code,
        "stack_shape": redact(stack or ""),
        "layer_hashes": list(layer_hashes or []),
    }
