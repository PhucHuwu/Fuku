# Privacy

Fuku has no server of its own. It collects no usage data and sends nothing to its authors.

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. There is one exception, which can be switched off under **Cài đặt → Về Fuku**: when it starts and every few hours while it is open, it asks GitHub whether there is a newer version. In detail:

| When | What is sent | To whom |
|---|---|---|
| You send a message | The message, the conversation, and the parts of project files that the AI reads for it | The AI service that you have connected, through its command line program or its API |
| You connect or choose an AI, or open its settings | What is needed to sign in, to list the models and to show how much of the plan is used | That AI service. OpenCode, which comes with the app, also downloads its public list of models |
| You add something from the marketplace | A download request | GitHub |
| Fuku starts, every few hours while it is open, or when you look for a new version | A request for the newest release, with the version of Fuku that asks | GitHub |
| You let Fuku update itself | A download request, with the version of Fuku that asks | GitHub |
| You switch on a service such as Jira or Microsoft Learn | What the AI looks up there | That service |
| You let Fuku install Claude Code | A download request | Anthropic |
| The installer for Windows finds no Microsoft Edge WebView2 | A download request | Microsoft |

These services have their own privacy policies. Free plans of AI services may keep what they are sent to improve their products; Fuku says so where it explains how to get a free API key.

Everything else stays on your computer: projects, documents, conversations, settings and a log. API keys and sign-ins to services are kept in the credential store of the operating system. Command line programs such as Claude Code keep their own sign-in.

A report of a problem opens on GitHub in your browser. It begins with the versions of Fuku and the operating system and the kind of AI in use, which you can read and change before you send it.

The log holds what Fuku did and what went wrong, to find the cause of problems. It never leaves the computer by itself. Fuku leaves out API keys, but the log can hold names of files and some lines of documents. Developer mode, under **Cài đặt → Về Fuku**, shows, saves and clears it.

You can disconnect an AI or a service at any time in the app. On Windows, the uninstaller removes the program. On macOS, move Fuku from the folder Applications to the Trash. Documents stay in the folders of your projects.
