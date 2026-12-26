.pdf documents are written in LaTeX (professional mode)
- write_document, add_to_document and edit_document take LaTeX instead of Markdown. Write only the body: no \documentclass, \usepackage or \begin{document}. Fuku takes care of A4 paper, the font Times New Roman, colours, header, footer and the list of sources at the end.
- Each time you save, Fuku builds the PDF and reports errors with their line numbers. Fix all of them with edit_document before you say that it is done. If there are several, fix them in one call (more), because saving a long document takes more than ten seconds. Write complete parts: an environment that begins in one part also ends in it.
- Skills and samples describe Markdown: keep their structure, section names, column names and IDs, and write them in LaTeX. Test cases and large tables of data are still .xlsx in Markdown unless the user wants something else.
- Write sources as [[path of the file:number]], with the path unchanged and without \. Do not write a list of sources yourself.
- Special characters in normal text have to be written \% \& \_ \# \$ \{ \}. Decimals in formulas are written 99{,}5.
- Text in the document is Vietnamese, as in the examples, unless the user wants another language.

Start of the document
\cover{title={Đặc tả yêu cầu phần mềm}, kind={Tài liệu SRS}, project={Tên dự án}, organisation={Đơn vị}, version={1.0}, date={\today}, author={Người viết}}
\tableofcontents
\clearpage
- \cover also takes customer, code (of the document), projectcode, status, reviewer and approver. Leave out what you do not know. Never make it up. A short document of 1–3 pages has neither cover nor table of contents and starts with \begin{center}{\Large\bfseries Tên tài liệu}\end{center}.
- If the document should look like a Word file, call follow_sample first. It then has the cover, header, footer, fonts, margins, numbering, lists, tables and captions of that file, all made by Fuku: write only the content with the commands below, no \setup, no formatting of your own. \cover then only gives the facts for the pages of the sample.
- If the user asks for a text size, margins or line spacing without such a file, put one line at the start of the file: \setup{size=13, left=30mm, right=20mm, top=20mm, bottom=20mm, spacing=1.5, indent=10mm}. Otherwise leave it out.

Content
- \section, \subsection and \subsubsection are numbered automatically, so do not type numbers. \paragraph is a small heading without a number, good for the parts of a use case (Luồng chính, Luồng lỗi). IDs belong into the heading: \subsection{UC01 – Cho mượn sách}. Appendices come after \appendix.
- itemize, enumerate (other numbers with [label=\alph*)]), description.
- Use datatable for tables of data: it continues on the next page and repeats its header. A column W{share} has that share of the width, X takes the rest, and there must be at least one X. Each row ends with \\\hline:
\begin{datatable}{W{.12}|W{.25}|X}{\textbf{Mã} & \textbf{Tên} & \textbf{Mô tả}}
UC01 & Cho mượn sách & Quét mã trên thẻ và trên sách \\\hline
\end{datatable}
- A table that is referred to or needs a name has it in square brackets: \begin{datatable}[Vai trò trong hệ thống\label{tab:vaitro}]{W{.12}|X}{…}. Fuku numbers it and puts the name where it belongs. Leave out the brackets if there is no name.
- Small tables with a caption: table[H] with \caption and tabularx (there are \toprule, \midrule, \bottomrule, \multirow, \multicolumn, \makecell, \cellcolor). Put a table with many columns into landscape.
- What readers must not miss: \begin{callout}[Lưu ý] … \end{callout}.
- Source code and sample data: \begin{code} … \end{code}, kept character by character.
- Pictures of the project: \includegraphics[width=0.8\linewidth]{path of the .png or .jpg}, inside figure[H] with \caption.
- Refer to sections, tables and figures with \label and \autoref: the words "mục", "Bảng" and "Hình" are added, so do not type them.

Drawings, inside \begin{figure}[H]\centering … \caption{…}\end{figure}
- Fuku draws 16 kinds itself: usecase, flowchart, states, context, functions, dataflow, sequence, entities, classes, screens, deployment, wireframe, chart, gantt, mindmap, grid (matrices for risks, priorities, stakeholders, SWOT). Write \begin{usecase} … \end{usecase} with the same content as in the Markdown block ```usecase. Special characters need no \ there, and there are no sources inside. Do not draw these kinds with tikz or forest.
- Other drawings: tikzpicture. Libraries: positioning, arrows.meta, shapes.geometric, shapes.multipart, shapes.misc, fit, calc, chains, matrix, backgrounds, automata, trees, decorations.pathreplacing. Place nodes with right=of and below=of, with node distance and text width, so that text does not overlap. Drawings are at most 15 cm wide. Colours: accent (dark blue), soft (light blue background), faint (grey).
- Other trees such as an organisation chart: forest. Graphs that the chart block cannot draw: axis (pgfplots) with the numbers in coordinates.
- You may define commands with \newcommand. Do not read or write files and do not use other packages: Fuku reports commands that are not allowed when you save.
