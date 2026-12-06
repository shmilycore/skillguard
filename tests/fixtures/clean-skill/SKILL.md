---
name: clean-skill
description: >-
  Summarise a local Markdown document into a short brief with the key
  headings preserved. Use it when the user asks for a document summary.
allowed-tools:
  - Read
  - Glob
---

# Markdown Summariser

## When to use

Use this skill when the user drops a `.md` file and asks for a summary.

## Workflow

1. Use the **Glob** tool to locate `*.md` in the working directory.
2. Use the **Read** tool on each candidate file.
3. Produce a brief with one bullet per level-2 heading.

## Constraints

- Do not invent facts that are not in the document.
- Keep the brief under 200 words.
- Always cite the source file path.
