"""KLL command line: ``python -m kll`` (and the ``kll`` console script).

Subcommands:
  preflight  read-only Potassium extension-point check (touches no executor)
  serve      run the local MCP server (requires the mcp SDK)
"""
import argparse
import json
import sys

from kll import __version__


def main(argv=None):
    parser = argparse.ArgumentParser(
        prog="kll", description="KLL - thin Potassium capture client / MCP")
    parser.add_argument("--version", action="version",
                        version="kll " + __version__)
    sub = parser.add_subparsers(dest="cmd")
    sub.add_parser(
        "preflight",
        help="read-only Potassium extension-point check (no executor touched)")
    sub.add_parser("serve", help="run the local MCP server")

    args = parser.parse_args(argv)

    if args.cmd == "preflight":
        from kll.bridge import detect_extension_points
        print(json.dumps(detect_extension_points(), indent=2))
        return 0
    if args.cmd == "serve":
        from kll.mcp_server import build_server
        build_server().run()
        return 0

    parser.print_help()
    return 0


if __name__ == "__main__":  # pragma: no cover
    sys.exit(main())
