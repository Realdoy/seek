# Seek plugin follow-up · 2026-12-21

On main through 86854f3. No installer built or published in this pass.
Pull main before building. The 0ca7f68 release copy predates these fixes.

- Session restore consolidates duplicate agent identities, preserving tabs, groups and window references. Personal spaces and separate profiles stay independent. Claude and Claude Code remain distinct.
- Claude Code setup checks the saved permission rule, accepts a UTF-8 BOM, respects an absolute CLAUDE_CONFIG_DIR and skips unchanged JSON writes. Desktop manages per-tool permissions itself.
- read_page(currentPage=true) reads the foreground selection and page together. The plugin encourages reusing a task tab.
- Three isolated Rust checks passed with temporary settings and simulated browser transport. Test the Windows installer with real Claude Desktop and Code across restarts and concurrent requests. Check for duplicate sidebar entries while running. Preserve private tabs and verify sensitive actions prompt as intended. Retest ZIP and EXE downloads before shipping.
- Google Search Console verified the site. Keep site/google6dfb87bc3e7f39b0.html. Sitemap submitted, first fetch failed although the public XML loaded. Recheck Search Console.
