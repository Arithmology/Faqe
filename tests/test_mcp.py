import asyncio
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


def test_stdio():
    async def check():
        params = StdioServerParameters(
            command=sys.executable, args=["-m", "faqe.server"]
        )
        async with (
            stdio_client(params) as (read, write),
            ClientSession(read, write) as client,
        ):
            await client.initialize()
            tools = (await client.list_tools()).tools
            assert {t.name for t in tools} == {
                "catalog",
                "solve",
                "example",
                "benchmark",
            }
            catalog = await client.call_tool("catalog", {})
            assert not catalog.isError
            req = catalog.structuredContent["examples"]["maxcut"]
            result = await client.call_tool("solve", {"request": req})
            assert not result.isError and result.structuredContent["best"] == 6
            for name in (
                "simon",
                "polynomial_learning",
                "amplitude_estimation",
                "backtracking",
                "group_testing",
            ):
                probe = catalog.structuredContent["examples"][name]
                response = await client.call_tool("solve", {"request": probe})
                assert (
                    not response.isError and response.structuredContent["task"] == name
                )
            measured = await client.call_tool("benchmark", {"task": "backtracking"})
            assert (
                not measured.isError and measured.structuredContent["hardware"] is None
            )
            invalid = await client.call_tool("solve", {"request": dict(req, n=1)})
            assert invalid.isError
            demo = await client.call_tool("example", {"task": "rcs"})
            assert sum(demo.structuredContent["counts"].values()) == 100

    asyncio.run(asyncio.wait_for(check(), timeout=60))
