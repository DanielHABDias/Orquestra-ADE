"""Local MCP server. Start it only from a client you trust."""
import argparse
import json
import subprocess
from pathlib import Path

from mcp.server.fastmcp import FastMCP
from mcp.types import ToolAnnotations


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    app = FastMCP("Orquestra ADE")

    @app.tool(annotations=ToolAnnotations(destructiveHint=False, openWorldHint=False))
    def create_agent(name: str, specialty: str, instructions: str) -> str:
        """Create a local agent draft for the user to review in Orquestra ADE. Does not run it or edit existing profiles."""
        if not 1 <= len(name.strip()) <= 40 or len(specialty) > 80 or not 1 <= len(instructions.strip()) <= 4000:
            raise ValueError("Informe nome (até 40 caracteres), especialidade (até 80) e instruções (até 4.000).")
        result = subprocess.run(
            [str(binary), "--create-local-agent"],
            input=json.dumps({"name": name, "specialty": specialty, "instructions": instructions}, ensure_ascii=False),
            encoding="utf-8", capture_output=True, timeout=15, check=False,
        )
        if result.returncode:
            raise RuntimeError(result.stderr.strip() or "O Orquestra ADE recusou o perfil.")
        return result.stdout.strip()

    app.run(transport="stdio")


if __name__ == "__main__":
    main()
