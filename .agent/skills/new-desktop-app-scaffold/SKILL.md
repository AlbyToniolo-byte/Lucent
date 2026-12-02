---
name: new-desktop-app-scaffold
description: Procedure to set up a new Tauri v2 + React desktop app in the Obsidian vault (COFFRE\App Development\05 - Projects\<ProjectName>): .cargo/config.toml pointing to C:/BuildCache/<project>, CLAUDE.md, SPEC.md, GEMINI.md, .gitignore. Use when the user starts a new desktop app project.
---

# Scaffold a new desktop app

Reference templates in the vault: `[[Modèle - CLAUDE.md]]`, `[[Modèle - SPEC.md]]`, `[[Modèle - GEMINI.md]]`, `[[Modèle - config.toml Cargo]]` (folder `05 - Projects\_Templates`).
Replace `<ProjectName>` (any case) and `<project>` (lowercase, no spaces).

## Steps
1. **Folder**: `C:\Users\ayoub\OBSIDIAN\OBSIDIAN BIG COFFRE\COFFRE\App Development\05 - Projects\<ProjectName>`. Never overwrite an existing folder: check first.
2. **Skeleton**: `npm create tauri-app@latest` (React + TypeScript), then `npm install`. Versions come from the CLI (`cargo add`, `npm install`), never guessed. Replace the default `<title>`.
3. **Build cache**: create `.cargo/config.toml`:
   ```toml
   [build]
   target-dir = "C:/BuildCache/<project>"
   ```
   One cache per project, outside the vault. The release binary then lands in `C:/BuildCache/<project>/release/`.
4. **`CLAUDE.md`** from `Modèle - CLAUDE.md`: paths, stack, commands, invariants, phase checklist. Created first.
5. **`SPEC.md`** from `Modèle - SPEC.md`: zero-error protocol, `Global\<Name>SingleInstanceMutex` mutex, security.
6. **`GEMINI.md`** from `Modèle - GEMINI.md` for Antigravity.
7. **`.gitignore`**:
   ```
   node_modules/
   dist/
   src-tauri/target/
   *.db
   *.db-wal
   *.db-shm
   *.tsbuildinfo
   # Local only: agent notes and drafts
   CLAUDE.md
   SPEC.md
   *PROMPT*.md
   .claude/
   ```
   Remove `.claude/` if the project's skills should be versioned.
8. **Skills**: copy the useful ones from `05 - Projects\_Skills\` to `.claude/skills/` and `.agent/skills/` (`win32-tauri-overlay-invariants`, `ios-liquid-glass-webgl2`, `windows-native-system-modules`).
9. **Gates**: `npm run build` and `cd src-tauri && cargo check`, 0 errors, 0 warnings.
10. **Archive**: create `01 - Learning\<ProjectName>\` with a MOC (frontmatter `title`, `tags`, `date`, `stack`, `status`, `summary`), `[[...]]` links, and a project note `05 - Projects\<ProjectName>.md`.
11. **Git**: `git init`, first commit. No remote is created without the user's OK.

## Guardrails
- No invented API keys, no paid service turned on without the user's OK.
- User confirmation before any critical system action (power, system files, registry).
- Tauri + React/TypeScript by default; Electron only if the Windows integration requires it.
