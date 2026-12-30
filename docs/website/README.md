# Website and tools

[Documentation](../README.md)

**What this is.** The site, its connections to Central and the tools it exposes. **For** web and client developers.

**In short.** The server renders the pages. Interactive parts call Central with the authority of the signed-in person.

## Design a page

- [Designing a page](website-design.md) — Use the same spacing, type, colours and controls on public pages and in the account area. These rules apply to `central-web`.
- [Using the website](navigation.md) — How pages move, read and respond to keyboard input.
- [Layouts by page](pages.md) — The same layout rules apply to the lists, chat, moderation and the start page.
- [Sources of the website artwork](assets-sunlight.md) — Keep the source and permitted use with each asset.

## Stay connected

- [Installing the website and enabling notifications](notifications.md) — The worker caches public assets. A person chooses which notifications to receive.
- [Live updates in the client](push-socket.md) — A socket carries updates for a signed-in account. Presence and table sharing follow the person’s choices.

## Ask for help or read data

- [What the assistant can do](assistant.md) — Central sends a bounded request to the model and checks the answer before returning it to the client.
- [Assistant requests and settings](assistant-settings.md) — The service bounds the text, checks the model’s answer and charges each request to a budget.
- [Read-only tools over MCP](mcp.md) — The Model Context Protocol exposes separate tools for public information, approved account reads and local operations.
