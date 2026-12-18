"""Local stdio MCP. No network listener, credentials or hardware submission."""

from .api import Request, catalog, example, solve
from .benchmarks import benchmark


def main():
    try:
        from mcp.server.fastmcp import FastMCP
    except ImportError as exc:
        raise SystemExit(
            "Install FAQE with the [agent] extra to run the MCP server"
        ) from exc
    server = FastMCP("faqe")
    server.tool()(catalog)
    server.tool()(example)
    server.tool()(benchmark)

    @server.tool(name="solve")
    def solve_tool(request: Request) -> dict[str, object]:
        """Run a supplied classical instance using the schema from catalog."""
        return solve(request)

    server.run(transport="stdio")


if __name__ == "__main__":
    main()
