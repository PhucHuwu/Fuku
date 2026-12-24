# Privacy

Fuku has no server of its own. It collects no usage data and sends nothing to its authors.

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. In detail:

| When | What is sent | To whom |
|---|---|---|
| You send a message | The message, the conversation, and the parts of project files that the AI reads for it | The AI service that you have connected, through its command line program or its API |
| You connect or choose an AI, or open its settings | What is needed to sign in, to list the models and to show how much of the plan is used | That AI service. OpenCode, which comes with the app, also downloads its public list of models |
| You add something from the marketplace | A download request | GitHub |
| You switch on a service such as Jira or Microsoft Learn | What the AI looks up there | That service |
| You let Fuku install Claude Code | A download request | Anthropic |
| The installer finds no Microsoft Edge WebView2 | A download request | Microsoft |

These services have their own privacy policies. Free models of OpenCode may keep what they are sent; Fuku says so and only uses them if you choose them.

Everything else stays on your computer: projects, documents, conversations and settings. API keys and sign-ins to services are kept in the credential store of the operating system. Command line programs such as Claude Code keep their own sign-in.

You can disconnect an AI or a service at any time in the app. The uninstaller removes the program. Documents stay in the folders of your projects.
