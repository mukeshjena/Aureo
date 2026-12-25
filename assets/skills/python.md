# Python
- A virtual environment per project: python3 -m venv .venv, and requirements.txt or pyproject.toml that lists what is used.
- Type hints on public functions, dataclasses or pydantic for data, pathlib for paths, f-strings, logging instead of print in libraries.
- Small modules, an if __name__ == "__main__" entry, argparse for commands with a helpful --help.
- Catch only errors you can handle, and never all of them silently. Use with for files and connections.
- Lists up to moderate sizes, generators for streams. For numbers use numpy or pandas without row loops.
- Tests with pytest: plain functions, fixtures, tmp_path, parametrize.
- Format with ruff format and check with ruff check when they are available.
