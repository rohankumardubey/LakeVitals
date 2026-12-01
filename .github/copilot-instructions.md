# LakeVitals

Follow the repository's `AGENTS.md`. Read `README.md` for the public overview,
`docs/ROADMAP.txt` for implementation tasks and their status, and
`docs/architecture.md` for component boundaries.
Use the relevant `.agents/skills/*/SKILL.md` as task guidance. The CLI supports
help/version; the library defines metadata/assessment contracts and a bounded
local Delta metadata reader. The checks library evaluates explicit small-file,
update-recency and partition-layout policies. Recency uses caller-supplied
assessment time. Partition rules preserve incomplete coverage. CLI scanning
and reports remain planned.
Follow AGENTS.md's local feature-branch workflow and leave changes
uncommitted for the user to commit and push manually.
