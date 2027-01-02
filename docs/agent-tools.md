# Agent tools

Tools are all that the AI can do in Fuku. They are defined in `crates/workspace/src/agent.rs`, and the engine offers them to the model over MCP.

| Purpose | Tools |
|---|---|
| Look at the project | `list_files`, `search`, `read_file`, `read_api`, `read_document`, `read_questions`, `read_contradictions`, `read_test_runs`, `read_feedback` |
| Write | `write_document`, `add_to_document`, `edit_document`, `comment_document`, `follow_sample` |
| Work with the user | `ask_user`, `propose_outline`, `show_plan`, `suggest_service` |
| Check | `check_document`, `check_readiness`, `confirm_sources`, `trace_coverage`, `trace_project`, `confirm_links`, `list_changes`, `impact_of_change`, `save_contradictions` |
| Design tests | `boundary_values`, `combine_conditions`, `screen_tests`, `api_tests`, `tests_to_repeat`, `create_test_run` |
| Remember | `save_terms`, `use_skill`, `save_skill` |

What a connected MCP server offers is added with names that begin with `service_`. The agent only sees the abilities that the user allows.

Which calls go through depends on the [permissions](security-model.md#what-the-ai-may-do-without-asking) that the user has chosen. A call that has to wait returns at once and tells the agent so. Engines would give up on a tool that waits for a person.

## When a tool is the right answer

Add a tool when the work has to be exact and code can do it: counting, comparing, calculating, laying out. Teach everything else with a [skill](skills.md). A skill can be changed by people who do not program, and does not take room in every conversation, as the description of a tool does.

## Adding a tool

1. Write the work as a function of the crate that owns the data, with tests that need no AI.
2. Describe the input as a struct with `Deserialize` and `JsonSchema`. The comments of its fields are read by the model, so write them in English like all texts for the AI.
3. Add a `tool!` in `agent.rs`. Its description says what it does and when to use it.
4. Say in `access.rs` what the tool changes. If it is not named there, the user has to be asked.
5. Return text that the model can act on. For a mistake, say what is wrong and what to do instead.
6. Report a step, so that the user sees what the AI is doing.
7. If a skill should use the tool, name it there.
8. Try it with a real model, not only with tests: does it choose the tool at the right moment, and does it get the input right?

A tool must never run a command, write outside of `.fuku`, or read a file without going through `Files` (`files.rs`), which refuses password files, private files and paths that leave the project.
