# Giai đoạn 1 – Trò chuyện để tạo tài liệu

Cập nhật: 25/12/2026

## Đã làm

| Phần | Kết quả |
|---|---|
| Bộ cài Windows | Cài cho riêng người dùng, không cần quyền admin. OpenCode đi kèm sẵn |
| Kết nối AI | Claude: Fuku tự cài Claude Code nếu máy chưa có, rồi mở cửa sổ của Claude Code để đăng nhập. ChatGPT: đăng nhập trên trang của OpenAI, cần gói Plus hoặc Pro. API key: dán vào, Fuku tự nhận ra provider và tự chọn model. Ollama, LM Studio trên máy: tự tìm thấy, bấm là dùng. Custom provider: chỉ cần base URL. Giữ được nhiều tài khoản, đổi ngay ở ô nhập |
| Model, effort | Danh sách model tải từ chính provider, bỏ các model không trò chuyện được. Chỉ hiện những effort mà model có |
| Context | Vòng tròn ở ô nhập cho biết model đang nhớ bao nhiêu token. Bấm vào thấy gồm những gì (file, tài liệu, skill, mô tả tool…), từng file tốn bao nhiêu, cả cuộc trò chuyện đã tốn bao nhiêu. Phần chia này do Fuku ước tính. Đầy 80% (đổi được) thì AI tự tóm tắt phần cũ, hoặc bấm để thu gọn ngay. Tin nhắn cũ vẫn xem được |
| Mức sử dụng | Input, cache và output dưới từng câu trả lời; biểu đồ theo ngày, tuần, tháng; chia theo model và dự án; 5 câu trả lời tốn nhất; chi phí theo giá người dùng nhập; cảnh báo khi vượt mức trong ngày; xuất CSV |
| Bật, tắt model | Mỗi AI đang dùng có danh sách model với nút bật tắt. Model đã tắt không hiện khi đổi AI |
| Model miễn phí | Dùng model miễn phí của OpenCode mà không cần tài khoản. Fuku nhắc rằng provider có thể lưu nội dung gửi đi |
| Chuột phải | Trên tin nhắn: sao chép, sửa và gửi lại, gửi lại, quay lại trước tin nhắn, rẽ nhánh, lưu để dùng lại. Trên câu trả lời: sao chép (giữ định dạng khi dán vào Word), trích dẫn, trả lời lại, rẽ nhánh, lưu thành tài liệu. Có menu riêng cho cuộc trò chuyện và tài liệu |
| Quay lại | Đưa mọi thứ về lúc trước một tin nhắn: chỉ tin nhắn, chỉ tài liệu, hoặc cả hai, chọn được từng tài liệu. Hiện trước tài liệu nào sẽ đổi. Hoàn tác được tới khi gửi tin nhắn mới |
| Dự án mẫu | Chưa có tài liệu thì bấm "Thử với dự án mẫu": một phòng khám hư cấu có biên bản họp, danh sách yêu cầu, ghi chép trao đổi và mã nguồn, trong đó có vài chỗ nói khác nhau để xem AI có nhận ra không |
| Dự án | Mở một thư mục, hoặc kéo thả vào cửa sổ. AI xem được Word, Excel, PDF, ảnh, file chữ và mã nguồn trong đó, không đọc file mật khẩu và không sửa file gốc |
| File và thư mục tham khảo | Cho AI đọc thêm file hoặc thư mục ngoài dự án, ví dụ quy định chung hoặc mã nguồn: bấm chọn hoặc kéo thả vào tab Tham khảo. Thư mục được đọc tại chỗ, file lẻ được chép vào chỗ riêng của Fuku nên dự án không bị thêm file. Dùng riêng cho một dự án hoặc cho mọi dự án. Tìm, nhắc bằng `@`, xem trước, trích nguồn và báo nguồn đã đổi như file của dự án. AI chỉ đọc; file ẩn, file mật khẩu và file riêng tư vẫn bị chặn |
| Trò chuyện | Chữ hiện dần, thấy AI đang đọc và viết gì, dừng được, thử lại, sửa và gửi lại tin nhắn cũ, đính kèm, kéo thả hoặc nhắc file bằng `@`. Lịch sử được lưu, nhắn tiếp được, ghim, đổi tên và tìm theo nội dung được |
| Không mất việc đang làm | Tin nhắn viết dở được giữ riêng cho từng cuộc trò chuyện, chỗ sửa tài liệu chưa lưu vẫn còn sau khi tắt app. Mở lại thì về đúng dự án, cuộc trò chuyện, tài liệu, cỡ và bố cục cửa sổ |
| Tìm | `Ctrl+F` tìm trong cuộc trò chuyện hoặc tài liệu đang xem. `Ctrl+K` tìm cuộc trò chuyện, tài liệu, file, skill và cả chữ bên trong tài liệu, bấm là tới đúng chỗ |
| Prompt | Thư viện prompt có tên và ô điền (`{{tên}}`, `{{mức: cao\|thấp}}`), gọi bằng `/`; có sẵn prompt cho BA và tester. Phím `↑` gọi lại prompt cũ. Dán đoạn dài thì thành file đính kèm |
| Danh sách trò chuyện | Đánh dấu chưa đọc, lưu trữ, chọn nhiều để lưu trữ hoặc xóa, có hoàn tác. Cuộc trò chuyện dài có nút xuống cuối và danh sách tin nhắn của mình. Sau khi viết xong có gợi ý bước tiếp theo |
| Tạo tài liệu bằng vài cú bấm | Hộp "Tạo tài liệu": chọn loại tài liệu, viết về phần nào, tên, định dạng, độ chi tiết, dựa trên file nào. Fuku soạn sẵn tin nhắn và mở cuộc trò chuyện mới. Tên trùng thì tự thêm số. Mở từ trang Tài liệu, trang bắt đầu, `Ctrl+K` hoặc `Ctrl+Shift+N`; mở từ một tài liệu hoặc file thì chọn sẵn nguồn đó |
| Duyệt dàn ý trước khi viết | AI đưa danh sách mục trước khi viết. Người dùng kéo để xếp lại, sửa tên, thêm, bỏ mục, đổi cấp, ghi điều muốn có trong từng mục, rồi AI viết đúng theo đó. Bật được cho mọi tài liệu dài trong Cài đặt |
| Hỏi lại và báo tiến độ | AI hỏi bằng câu có sẵn phương án để bấm chọn, có ô cho ý khác. Việc dài có danh sách bước, tích dần khi làm xong |
| Hàng đợi, rẽ nhánh | Nhắn tiếp khi AI đang làm, tin nhắn chờ tới lượt. Rẽ nhánh từ một câu trả lời để thử hướng khác. Xuất cuộc trò chuyện ra Word, lưu một câu trả lời thành tài liệu |
| Ảnh | Dán ảnh chụp màn hình hoặc dùng ảnh trong dự án. AI nhìn được ảnh và chèn vào tài liệu Word, Excel, PDF |
| Quy ước dự án | Đặt một lần, AI làm theo trong mọi cuộc trò chuyện của dự án. Chia nhóm cách gọi tên, đánh mã, văn phong, bắt buộc có, không được làm; có gợi ý bấm để thêm, nhờ AI đề xuất, chép từ dự án khác, thêm từ phần bôi đen trong cuộc trò chuyện |
| Các trang danh sách | Tài liệu, Skill và Marketplace tự xếp vừa cửa sổ và chia trang nên không phải cuộn. Có tìm kiếm, lọc theo nhóm, và sắp xếp ở trang Tài liệu |
| Tài liệu | Xem trước Word và Excel, bấm nguồn để xem đoạn gốc, bôi đen để yêu cầu sửa, tự sửa, mục lục, lịch sử phiên bản (ai viết, ở tin nhắn nào, xem, so sánh, dùng lại), đổi tên, nhân bản, xuất file. File xuất ra không kèm nguồn, bật được trong Cài đặt hoặc chọn riêng cho từng lần xuất |
| Điểm cần xác nhận | Fuku gom các chỗ tài liệu ghi "cần xác nhận" thành danh sách có sẵn ô trả lời, kèm đề xuất của AI để bấm chọn. Trả lời xong thì gửi một lần, AI ghi vào tài liệu và bỏ chỗ đánh dấu |
| Q&A | Trang riêng gom điểm cần xác nhận và chỗ AI tự giả định của mọi tài liệu; câu trùng nhau chỉ hỏi một lần. Xuất ra Excel có ô trả lời và danh sách phương án để khách điền; nhận file về (kể cả khi khách đã đổi cột, thêm dòng) thì Fuku ghép câu trả lời, ghi ai trả lời, rồi gửi AI cập nhật các tài liệu trong một lần. Câu đã trả lời được giữ lại để AI không hỏi lại |
| Nhập góp ý từ file | Đọc nhận xét và track changes trong Word, nhận xét trong Excel, ghi chú trong PDF. Người góp ý sửa thẳng vào chữ thì Fuku so với đúng bản đã gửi để thấy từng chỗ; ô trống được điền (kết quả test, câu trả lời) cũng được nhận ra. Người dùng chọn nhận chỗ nào; chỗ sửa được ghi thẳng vào tài liệu hoặc gửi AI xử lý. Hoàn tác được |
| Đưa sang công cụ khác | Test case thành file nhập cho Azure DevOps Test Plans, TestRail, Xray, Zephyr Scale hoặc bảng từng bước cho công cụ khác; epic, user story, yêu cầu và bug cho Jira, Azure Boards; test case hoặc acceptance criteria thành scenario Gherkin (tiếng Anh hoặc tiếng Việt); cả tài liệu thành một trang web hoặc Markdown kèm hình. Hộp thoại cho xem trước các dòng đầu, báo test thiếu kết quả mong đợi, chỗ còn giả định, cột không có chỗ, và chỉ cách nhập. Định dạng theo tài liệu công khai của từng công cụ, chưa thử nhập vào công cụ thật |
| Bìa và mẫu Word | Chọn bìa có sẵn (cơ bản, hiện đại, hành chính) với logo và màu riêng, hoặc **đưa một file Word của công ty**: Fuku giữ bìa, header, footer, kiểu chữ, kiểu bảng, kiểu đánh số rồi điền tài liệu vào. Fuku tự nhận ra đâu là tên dự án, mã tài liệu, phiên bản, người duyệt, bảng lịch sử thay đổi và chỗ nội dung bắt đầu; nhận sai thì bấm vào chữ trên trang xem trước để sửa. Bảng lịch sử thay đổi được gợi ý từng dòng từ những gì đã đổi giữa hai phiên bản (thêm UC02, sửa UC05…). Có watermark, tự mất khi tài liệu được duyệt. Dùng chung cho cả dự án hoặc riêng một tài liệu. Không cần AI |
| Mẫu Excel của công ty | Đưa một bộ kịch bản kiểm thử cũ hoặc biểu mẫu vào: Fuku nhận ra bìa, bảng ghi nhận thay đổi, sheet tổng hợp, sheet của từng chức năng, các cột, màu của từng cấp nhóm và công thức đếm. Test cũ bị bỏ, mỗi màn hình trong tài liệu thành một sheet, sheet tổng hợp có đủ dòng và công thức trỏ đúng chỗ. Cột nào của tài liệu không có trong mẫu thì Fuku nói trước. File chỉ có một sheet test thì mọi màn hình nằm chung sheet đó. Không cần AI |
| Baseline | Chốt cả bộ tài liệu tại một thời điểm, có tên và ghi chú. Baseline giữ bản sao riêng nên sửa, đổi tên hay xóa tài liệu sau đó không ảnh hưởng. So với hiện tại hoặc với baseline khác: tài liệu nào mới, đổi, bị xóa, mã nào thêm, sửa, bỏ, đoạn nào khác. Xuất danh sách thay đổi ra Excel, xuất lại cả bộ như lúc chốt, hoặc nhờ AI viết tóm tắt |
| Thuật ngữ | Tab trong trang Quy ước dự án: từ phải dùng, nghĩa, các từ khác không được viết thay. AI nhận danh sách này trong mọi cuộc trò chuyện. Fuku đếm chỗ viết khác trong tài liệu và thay được ngay, không cần AI. AI có thể lập danh sách từ tài liệu đang có |
| Thay chữ | Tìm một từ trong mọi tài liệu, xem từng chỗ, bỏ chọn chỗ không muốn rồi thay một lượt. Tự viết hoa theo từ cũ, giữ nguyên nguồn trích dẫn, đường dẫn và lệnh LaTeX. Mỗi tài liệu có thêm một bản mới, hoàn tác được |
| Chất lượng yêu cầu | Tab "Chưa rõ" trong Traceability: từ mơ hồ, để ngỏ, nhiều yêu cầu trong một mã, yêu cầu phi chức năng thiếu con số, câu quá dài hoặc quá ngắn, trùng nhau, user story thiếu acceptance criteria. Dựa trên quy tắc viết yêu cầu của INCOSE và EARS, không cần AI. AI viết lại được các yêu cầu này và tự kiểm bằng cùng bộ quy tắc |
| Trạng thái tài liệu | Bản nháp, chờ duyệt hoặc đã duyệt, gắn với đúng bản lúc duyệt; sửa tiếp thì hiện "Đã sửa sau khi duyệt", bấm vào để so với bản đã duyệt. Trang Tài liệu hiện trạng thái của từng tài liệu |
| Sửa nhanh | Bôi đen một đoạn rồi chọn trong 12 việc có sẵn: ngắn gọn hơn, chi tiết hơn, dễ hiểu hơn, trang trọng hơn, sửa chính tả, viết cho test được, dịch sang tiếng Anh, thành bảng, thành danh sách, thêm sơ đồ, giải thích, kiểm tra với nguồn. Có cả trong menu chuột phải |
| Chỗ AI vừa sửa | AI sửa xong thì chỗ mới có nền xanh, có nút tới từng chỗ. Màn hình so sánh cho bỏ riêng từng chỗ không ưng rồi lưu thành bản mới. Tắt được trong Cài đặt |
| Nhận xét | Ghi nhận xét ở nhiều chỗ trong tài liệu, chọn nhận xét nào gửi AI sửa, sửa lại lời nhận xét trước khi gửi |
| Nhờ AI review | Chọn góc nhìn (khách hàng, developer, tester, bảo mật, người dùng cuối, PM, câu chữ), AI đọc như người đó và ghi nhận xét vào đúng chỗ trong tài liệu, không tự sửa. Đưa checklist của công ty vào cũng được |
| Khoanh vùng | Kéo chuột khoanh một chỗ trong tài liệu, sơ đồ, PDF hoặc ảnh; Fuku chụp đúng vùng đó và gửi AI kèm yêu cầu |
| Nguồn đã đổi | Khi file nguồn đổi sau lúc viết, Fuku chỉ ra đoạn cũ và đoạn mới. Người dùng nhờ AI cập nhật, bấm "Vẫn đúng", hoặc cập nhật vị trí nếu đoạn đó chỉ dời chỗ |
| Traceability | Trang riêng cho cả dự án: mỗi yêu cầu có mã được nhắc tới ở tài liệu, test nào; bao nhiêu yêu cầu đã có test. Khi một yêu cầu đổi, Fuku chỉ ra những chỗ viết theo yêu cầu cũ ở mọi tài liệu, cho so sánh trước và sau, rồi nhờ AI cập nhật hoặc bấm "Vẫn đúng". Bấm vào mã thì tới đúng dòng. Xuất matrix ra Excel. Fuku tự đối chiếu theo mã, không tốn token |
| Thùng rác | Tài liệu và cuộc trò chuyện đã xóa giữ 30 ngày, có nút hoàn tác ngay lúc xóa. Xuất mọi tài liệu thành một file .zip |
| Chế độ chuyên nghiệp | Nút bật trong khung soạn tin. AI viết bằng LaTeX, Fuku dựng PDF có bìa, mục lục, công thức, sơ đồ và biểu đồ. Xem trước từng trang, bấm nguồn, phóng to, bôi đen để yêu cầu sửa; xuất PDF hoặc mã LaTeX; đổi qua lại với Word. Không cần cài LaTeX, không cần mạng để dựng |
| Slide PowerPoint | "Làm slide trình bày cho Ban giám đốc" hoặc bấm "Viết lại thành slide PowerPoint" từ một tài liệu. AI chỉ viết nội dung; Fuku chia cột, thẻ, bảng, sơ đồ, chọn cỡ chữ vừa slide và báo slide nào quá nhiều chữ hoặc hình quá nhỏ. Xem trước đúng như file, trình chiếu ngay trong app kèm ghi chú cho người nói. Chọn được font và màu. Đọc được cả file .pptx trong dự án, gồm ghi chú |
| Use case diagram | Vẽ từ tài liệu và mã nguồn, thành file riêng hoặc trong SRS. Phóng to, lưu ảnh, bấm để yêu cầu sửa. Dùng Times New Roman của máy; máy không có thì dùng Tinos, font mở có chữ rộng bằng nhau |
| Flowchart quy trình | Có làn cho từng vai trò, bước, quyết định và nhánh quay lại. Dùng được trong Word, Excel, PDF và xem trước. AI chỉ khai báo bước và mũi tên; Fuku tự xếp chỗ, đi dây để các đường không đè lên nhau. Mã bước trong hình và trong bảng được đối chiếu tự động |
| State diagram | Vòng đời của đơn hàng, lịch hẹn, phiếu mượn…: AI khai báo trạng thái và việc làm đổi trạng thái, Fuku xếp chỗ và vẽ. Fuku báo khi có trạng thái không tới được, không có lối ra, một việc dẫn tới hai nơi mà không ghi điều kiện, hoặc sơ đồ lệch với bảng chuyển trạng thái |
| Biểu đồ khác của SRS | Context, functional decomposition, DFD, sequence, ERD, class, screen flow, deployment và wireframe có đánh số. Cùng cách làm: AI khai báo, Fuku xếp chỗ và vẽ, dùng được trong Word, Excel, PDF và xem trước |
| Biểu đồ số liệu, kế hoạch, ý tưởng | Biểu đồ cột, thanh, đường, tỷ lệ, tròn; Gantt chart; mind map; ma trận rủi ro, ưu tiên, stakeholder và SWOT. Màu của Pass, Fail, Blocked và mức độ lỗi luôn giống nhau. Fuku báo khi hình khó đọc hoặc số trong hình khác số trong bảng. Dùng được trong Word, Excel, PDF, PowerPoint và xem trước |
| Vẽ biểu đồ từ bảng | Rê chuột vào một bảng có số liệu, ngày hoặc mức độ rồi bấm "Vẽ biểu đồ": Fuku chọn sẵn kiểu hợp với bảng, bỏ dòng tổng, đặt chú thích và đánh lại số hình; người dùng đổi kiểu, cột, dòng, đơn vị, mốc so sánh và thấy ngay. Biểu đồ đã có thì bấm "Chỉnh". Không cần AI |
| SRS đầy đủ | Skill "Viết SRS" có 14 chương theo ISO/IEC/IEEE 29148 và 12 loại biểu đồ. Fuku tự đối chiếu và báo chương hoặc biểu đồ nào còn thiếu; không cần thì tài liệu phải ghi lý do |
| Dữ liệu test | Giá trị quanh giới hạn của từng trường (số, chữ, dãy số, ngày, giờ) và tổ hợp điều kiện: mọi tổ hợp cho decision table, hoặc pairwise với ít dòng. Fuku tính bằng code rồi ghi thẳng vào Excel, AI chỉ khai báo giới hạn và điều kiện |
| Test case tới từng thành phần | AI khai báo màn hình có những ô nhập, danh sách, nút nào, Fuku lập các test thường gặp cho từng thứ: mặc định, bắt buộc, độ dài, sai kiểu, lựa chọn, file tải lên, phím Tab, chèn script và câu lệnh SQL. Mã nối tiếp, chia nhóm theo từng thành phần, chỗ yêu cầu chưa nói thì báo lại cho AI hỏi |
| Bảng dài và bảng các bước | Bảng chia nhóm nhiều cấp, gập được khi xem trước và trong Excel; bảng có dòng tên phía trên; bảng các bước mà mỗi bước có nhiều đoạn, danh sách, khối code. Dùng được trong Word, Excel, PowerPoint và khi đưa sang công cụ khác |
| Đọc file Word và Excel | Giữ chỗ của ô trống, hiện số thứ tự tự động, ô gộp, cấp của nhóm, sheet ẩn và kết quả công thức. AI thấy bảng gần như người mở file thấy |
| Skill | 23 skill có sẵn cho BA và Tester; thêm từ Marketplace hoặc từ tài liệu mẫu; gửi skill của mình cho người khác bằng file .zip. Lưu câu hay nhắn để dùng lại bằng `/` |
| Marketplace | 40 skill, 12 MCP và 10 plugin để cài bằng một nút, **riêng cho dự án đang mở hoặc cho mọi dự án**. Thêm được từ GitHub, thư mục, file .zip và plugin theo dạng của Claude Code; kết nối MCP server bằng URL, hoặc nhờ AI đề xuất rồi tự bấm đồng ý |
| MCP | Jira, Confluence, Trello, Linear, ClickUp, monday.com, Notion, Canva (đăng nhập bằng trình duyệt); Microsoft Learn, Context7, DeepWiki (không cần tài khoản). AI chỉ được dùng việc "chỉ đọc", việc thay đổi dữ liệu phải do người dùng bật từng cái |
| Công cụ kiểm tra | Nguồn trích dẫn, mã trùng hoặc thiếu, sơ đồ lệch với tài liệu hoặc lệch nhau, SRS còn thiếu mục nào, từ mơ hồ, ô trống; đối chiếu yêu cầu với test case. AI tự dùng, và người dùng cũng bấm được mà không tốn lượt AI |
| Thông báo | Khi người dùng đang ở cửa sổ khác, Windows báo AI đã xong, đang hỏi gì hoặc gặp lỗi gì. Bấm vào thì tới đúng cuộc trò chuyện, kể cả của dự án khác |
| Bản mới | Mỗi ngày một lần, Fuku hỏi GitHub về bản mới nhất (tắt được). Có thì hiện ở thanh bên, bấm vào đọc có gì mới rồi tới trang tải; bỏ qua được một bản. Chưa tự cập nhật |
| Hỗ trợ | Chép thông tin về phiên bản, hệ điều hành và loại AI để gửi người giúp, hoặc mở GitHub với thông tin đó điền sẵn. Không có tên, đường dẫn, base URL hay API key |
| Giao diện | Đổi tới đâu thấy ngay tới đó trong ô xem trước. Màu sắc: sáng, tối hoặc theo máy; 6 bộ màu sáng, 6 bộ màu tối; 9 màu nhấn và màu riêng (tự chỉnh để vẫn đọc được); nút chính theo màu nhấn; tương phản cao; xem tài liệu trên nền tối. Chữ: cỡ toàn bộ giao diện, 8 font (5 font đi kèm app, đủ dấu tiếng Việt), font, cỡ và giãn dòng riêng cho tin nhắn, cỡ chữ khi xem tài liệu. Trò chuyện: chiều rộng, kiểu tin nhắn, ẩn gợi ý. Bố cục: độ thoáng, góc bo, thanh bên trái hoặc phải, chiều rộng và các mục của nó, giảm chuyển động |
| Cài đặt | Trang riêng có 13 mục và ô tìm. Ứng dụng: báo khi AI làm xong (4 kiểu tiếng, chỉnh được âm lượng), giữ máy thức, đổi phím tắt. Trò chuyện: phím gửi, xếp hàng hoặc dừng để gửi ngay, kiểm tra chính tả. AI: effort, độ dài câu trả lời, khi chưa rõ thì hỏi hay giả định, tự kiểm tra sau khi viết, ngưỡng thu gọn. Tài liệu: font, cỡ chữ, giãn dòng, lề, số trang của file Word, tên file xuất. Riêng tư: file AI không được xem. Xuất, nhập và đặt lại cài đặt |

## Đã thử

Trong ứng dụng thật, với **model giả lập**: kết nối bằng API key, đổi model, viết SRS có sơ đồ bằng skill, phóng to sơ đồ, xem nguồn, sửa một đoạn, xem bản cũ, viết test case, dừng rồi nhắn tiếp, lưu skill, tự sửa và so sánh, quy ước dự án, gửi lại tin nhắn cũ, tìm và ghim cuộc trò chuyện, viết tài liệu ở chế độ chuyên nghiệp, trả lời câu hỏi bằng nút, dán ảnh, xếp hàng tin nhắn, rẽ nhánh, nhận xét, quay lại rồi hoàn tác, thu gọn hội thoại, cập nhật nguồn đã đổi, xóa và khôi phục, đọc và trích nguồn từ thư mục tham khảo, tắt rồi mở lại giữa chừng, tìm chữ, điền prompt, lưu trữ nhiều cuộc trò chuyện, trả lời điểm cần xác nhận, duyệt tài liệu rồi sửa tiếp, dự án mẫu, báo có bản mới, thêm bìa rồi đổi sang file của công ty, xuất Word, Excel và PDF. CI lặp lại việc này với bản đã cài trên Windows. Nhờ đó tìm ra và sửa hai lỗi: cửa sổ trắng trơn sau khi một thông báo lỗi biến mất, và nút "Mục lục" biến mất khi cửa sổ nhỏ.

Riêng **bìa và mẫu Word**, thử bằng code:

- 7 mẫu tự dựng theo các kiểu hay gặp: bìa có ô thông tin của Word, bìa gõ tay không dùng style, văn bản hành chính, file có style tiếng Việt, template `.dotx` trống. Tài liệu ra đúng kiểu chữ, kiểu bảng, số thứ tự của mẫu.
- Một tài liệu giải pháp thật dài hơn 300 trang, chỉ để ở máy thử: giữ đúng bìa, bảng ghi nhận thay đổi 7 cột, header và footer.
- 167 file Word lấy từ các gói mã nguồn mở: 165 file xuất được, 2 file bị từ chối kèm lý do (file hỏng, file dạng Strict). Bộ kiểm tra cấu trúc báo lỗi ở 10 file, đều là lỗi có sẵn trong file gốc.

## Thử với Claude thật

Dữ liệu tự tạo, có cài sẵn lỗi để chấm: `evals/library` (thư viện trường: biên bản họp, email, mã nguồn) và `evals/meeting-rooms` (đặt phòng họp: thêm SRS, kết quả kiểm thử, biên bản nghiệm thu mẫu). Mới thử một, hai lượt cho mỗi skill.

| Yêu cầu | Kết quả |
|---|---|
| "Viết SRS cho dự án này" | Tự chọn đúng skill, nhận ra cả ba chỗ mâu thuẫn và hỏi trước khi viết. Sau đó viết SRS có 10 chức năng, 20 quy tắc và 15 điểm cần xác nhận, mất khoảng 2 phút |
| "Viết test case cho SRS.docx" | 111 test case trong 11 sheet, yêu cầu nào trong SRS cũng có test. Mất khoảng 2 phút rưỡi |
| "Vẽ use case diagram cho dự án này" | Vẽ được ngay lần đầu: 10 use case, 6 actor, có cả "Bộ hẹn giờ" và dịch vụ gửi tin. Hỏi lại 3 điểm có thể làm đổi sơ đồ. Mất chưa tới 1 phút |
| "Thêm use case diagram vào SRS.docx" | Đủ 10 use case của SRS, giữ nguyên mã và tên. Tự nhận ra actor "Hệ thống" trong SRS là không đúng và đề nghị sửa. Mất chưa tới 1 phút |
| "Viết SRS cho dự án này", chế độ chuyên nghiệp | PDF 16 trang có bìa, mục lục, use case diagram, 9 use case, 15 quy tắc và danh sách nguồn. Mất khoảng 2 phút rưỡi, trả lời câu hỏi rồi sửa lại thêm hơn 1 phút |
| "Mô tả quy trình mượn, trả và gia hạn sách, có sơ đồ quy trình và biểu đồ", chế độ chuyên nghiệp | PDF 10 trang, ba flowchart và một biểu đồ, chữ và mũi tên không đè nhau. Lần viết đầu có lỗi LaTeX, AI tự sửa theo báo lỗi. Biểu đồ chỉ có hai cột vì nguồn chỉ ghi "60–80 lượt", AI nói rõ là không tự thêm số. Mất khoảng 1 phút rưỡi |
| "Viết lại SRS.docx thành bản chuyên nghiệp" (nút có sẵn trong app) | PDF 20 trang sau 2 phút. So bằng code: đủ 37 mã và 73 nguồn, không mất chữ nào của nội dung |
| "Viết hướng dẫn sử dụng cho lễ tân từ các ảnh màn hình", dự án chỉ có 3 ảnh | Đọc đúng chữ, nút và trạng thái trong ảnh, chèn cả 3 ảnh đúng chỗ. Chỗ ảnh không cho biết thì ghi "cần xác nhận" thay vì đoán. Khoảng nửa phút |
| "Viết báo cáo lỗi có kèm ảnh màn hình", chế độ chuyên nghiệp | PDF 3 trang có ảnh. Tự chỉ ra điều tester cần thử lại: lần sai trước đó có thể đã được tính. Khoảng 20 giây |
| "Viết tài liệu cho dự án này", cố ý mơ hồ | Hỏi 3 câu có phương án để chọn, trong đó có chỗ biên bản và mã nguồn nói khác nhau, rồi dừng chờ |
| Đổi mã nguồn từ 24 thành 12 giờ, rồi "cập nhật SRS.docx" (nút có sẵn trong app) | Sửa đúng các chỗ ghi 24 giờ và số dòng của nguồn, giữ nguyên phần khác. Nhắc rằng con số này chưa có trong biên bản họp. 10 giây |
| "Sinh dữ liệu test cho việc mượn và gia hạn sách" | Hơn 1 phút: 58 dòng boundary value và 2 decision table có 14 và 12 tổ hợp. Ngày hạn trả tính đúng, bỏ đúng tổ hợp không thể xảy ra, ghi lại cả hai chỗ nguồn nói khác nhau và hỏi độ dài mã thẻ thay vì tự đặt |
| "Viết SRS đầy đủ cho dự án này" (thư viện), sau khi có đủ 12 loại biểu đồ | 5 phút: Word 45 trang, đủ 14 chương, 20 hình của 11 loại, 13 use case, 18 quy tắc, 21 điểm cần xác nhận. Fuku báo chỗ thiếu, AI tự bổ sung |
| "Viết SRS đầy đủ cho dự án này" (đặt phòng họp), chế độ chuyên nghiệp | Lần đầu gần 10 phút: PDF 40 trang, 14 chương, 17 hình, tự chỉ ra ba lỗi của bản thử. Sau khi AI sửa được nhiều chỗ trong một lần: còn gần 6 phút |
| "Thêm class diagram vào SRS" | Lần đầu AI chỉ đọc được phần đầu của tài liệu dài và phải dò mò. Nay tài liệu dài được đọc theo mục lục từng phần: thêm đúng mục, kèm bảng hành động, 49 giây |
| "Vẽ state diagram của một cuốn sách" | 37 giây: 6 trạng thái, đủ bảng trạng thái và bảng chuyển. Ghi lại hai chỗ nguồn mâu thuẫn, hỏi 4 điều nguồn chưa nói thay vì tự vẽ thêm |
| "Vẽ state diagram của một lượt đặt phòng", chế độ chuyên nghiệp | 48 giây: 7 trạng thái, sơ đồ khớp với bảng chuyển. Chỉ ra SRS, biên bản và mã nguồn ghi ba hạn hủy khác nhau |
| "Viết SRS cho dự án này", dự án mẫu có sẵn trong app | Sau 13 giây hỏi đúng ba chỗ các nguồn nói khác nhau hoặc bỏ ngỏ: hạn hủy 24 hay 12 giờ, nhắc lịch trước 1 ngày hay 2 giờ, bác sĩ báo nghỉ thì ca đã đặt ra sao |
| "Viết tài liệu yêu cầu cho riêng chức năng hủy và đổi lịch, chỗ nào chưa rõ thì ghi vào phần điểm cần xác nhận", dự án mẫu | 21 giây: 6 yêu cầu, 3 acceptance criteria, 6 điểm cần xác nhận và 2 giả định, Fuku gom đủ cả 8 điểm. Khi đã dặn AI ghi thêm cột Đề xuất thì cả 7 điểm của lần viết sau đều có câu trả lời để bấm chọn |
| Trả lời 5 trong 8 điểm đó, bằng đúng tin nhắn mà nút "Gửi AI cập nhật" soạn ra | 27 giây: đổi mọi chỗ ghi 24 giờ và giờ trong ví dụ, thêm hai yêu cầu, bỏ ghi chú giả định, điểm chưa trả lời thì giữ lại. Tách thêm một câu hỏi vì câu trả lời mới nói về đổi hộ, chưa nói về hủy hộ |
| Hỏi một câu, bấm "Thu gọn hội thoại", rồi hỏi "Tôi vừa hỏi gì?" | Bản tóm tắt giữ đúng yêu cầu, con số, nguồn và chỗ hai nguồn nói khác nhau. AI trả lời đúng mà không đọc lại file. Vài giây |

Các skill còn lại, chấm theo lỗi cài sẵn và số đếm bằng code. Mỗi lần mất từ 20 giây tới gần 2 phút:

| Skill | Kết quả |
|---|---|
| Biên bản họp | Tách đúng điều đã chốt với điều mới đề xuất. Việc không ai nhận thì ghi "Cần xác nhận", ý kiến không rõ của ai thì không gán tên |
| Rà soát yêu cầu | 26 góp ý, trong đó có đủ 13/13 lỗi cài sẵn trong SRS |
| Test report | 164 test, mọi số theo chức năng và mức ưu tiên đều đúng. Chỉ ra bảng tổng hợp gõ tay bị sai và một lỗi ghi "đã sửa" nhưng test vẫn không đạt |
| Mô tả chức năng từ mã nguồn | Tìm đủ 8/8 chỗ bất thường đã cài, và một lỗi thật ngoài dự kiến: đặt được lịch qua đêm |
| Câu hỏi làm rõ yêu cầu | 27 câu có phương án trả lời, đủ mọi chỗ các nguồn nói khác nhau |
| Đối chiếu yêu cầu với test | Đúng 4 yêu cầu chưa có test và 2 test không thuộc yêu cầu nào |
| Phân tích thay đổi | "Giáo viên chỉ được mượn 5 cuốn trong 30 ngày": đúng 5 test phải sửa trong 111 test, 2 quy tắc và 1 dòng mã nguồn. Tự nêu câu hỏi về sách giáo viên đang giữ theo hạn mức cũ |
| Test plan | Hỏi về người, ngày giao và phạm vi thay vì tự đặt ra. Chia hai đợt 62 và 49 test, mọi số đều khớp với bộ test |
| User story | 14 story, 61 acceptance criteria, phủ cả 10 chức năng của SRS |
| Mô tả quy trình | Hỏi trước khi viết. Phần hiện tại mà nguồn không nói thì ghi "Chưa có thông tin" hoặc "Giả định". Lúc thử, bản Word chưa có flowchart; nay đã có |
| Học mẫu | Học từ 2 biên bản nghiệm thu, không giữ lại tên hay số liệu cũ. Dùng lại ở dự án khác thì đúng thứ tự mục, đúng cột và câu chữ |

Thử lại riêng phần flowchart: quy trình mượn trả sách ra 2 flowchart có làn trong 34 giây, quy trình đặt phòng họp ra 1 flowchart 17 bước vừa một trang trong 70 giây. Hình khớp với bảng bước, tự chỉ ra chỗ hai nguồn nói khác nhau (14 và 10 ngày).

Những lần thử này làm lộ ra lỗi của Fuku khi xuất file, đã sửa:

- Nguồn trong Excel ghi "đoạn 167", không ai tìm lại được. Giờ ghi tên sheet và số dòng, với PDF thì ghi số trang.
- Mã test bị ngắt đôi trong bảng Word, cột chữ dài thì hẹp mà cột ngắn lại rộng.
- Biên bản theo mẫu bị đánh số hai lần ("2. II."), quốc hiệu nằm dưới tiêu đề, phần ký có khung và rơi sang trang riêng.

Đọc lại không thấy số liệu nào bị bịa: phần lớn chỗ AI tự đề xuất đều ghi "(Giả định, cần xác nhận)". Còn một số luồng lỗi AI tự thêm mà không ghi, ví dụ thẻ không hợp lệ.

Thử lại: `fuku chat evals/library "Viết SRS cho dự án này"`.

## An toàn của Marketplace

- Agent vẫn chỉ dùng công cụ của Fuku. MCP server do Fuku kết nối rồi đưa cho agent từng việc mà người dùng cho phép.
- Fuku không chạy chương trình nào từ Marketplace: MCP kiểu lệnh (`command`), hook, lệnh và agent phụ trong plugin bị bỏ qua và có báo cho người dùng.
- Skill của cộng đồng được tải từ đúng phiên bản đã đọc qua, có mã kiểm tra SHA-256. Nội dung khác đi thì không cài.
- Điều đang bật được lưu trong dữ liệu của app, không lưu trong thư mục dự án. Một dự án lấy từ nơi khác về không tự bật được gì.
- API key, token, Client ID và phiên đăng nhập nằm trong kho khóa của hệ điều hành.
- AI chỉ đề xuất MCP bằng một thẻ trong cuộc trò chuyện. Người dùng thấy địa chỉ và tự bấm thì mới kết nối.
- Google Docs và Google Drive chỉ được xin quyền đọc, trừ khi người dùng bật quyền sửa trước khi đăng nhập.

Đã kiểm tra với MCP server thật: ba cái mở trả về danh sách việc làm được; bảy cái còn lại mở được trang đăng nhập. Claude thật đã tra Microsoft Learn qua Fuku và trả lời đúng, có dẫn nguồn (`fuku chat --with service/microsoft-learn <thư mục> "…"`). Google không cho ứng dụng tự đăng ký nên người dùng tự tạo Client ID rồi dán vào Fuku; đã kiểm tra tới trang đăng nhập của Google. Figma và Asana chưa cho ứng dụng tự đăng ký nên chưa có trong kho.

## Chưa thử

- Đăng nhập bằng tài khoản thật vào Google Docs, Jira, Notion và các dịch vụ khác. Mới thử trọn vòng với dịch vụ giả lập.
- Chất lượng tài liệu khi AI dùng skill trong Marketplace.

- **Chất lượng với engine khác Claude Code**, và khi chạy lặp lại nhiều lần.
- Model miễn phí của OpenCode trả lời thật. Đã tới được máy chủ của họ và nhận đúng thông báo hết lượt miễn phí của mạng máy thử; OpenCode gốc cũng bị từ chối như vậy.
- Đăng nhập ChatGPT và Claude thật trong ứng dụng trên Windows, gồm cả lúc Fuku tự cài Claude Code rồi mở cửa sổ đăng nhập.
- API key thật của từng provider, Ollama và LM Studio thật. Mới thử với máy chủ giả lập theo đúng tài liệu của họ.
- Tài liệu thật của công ty và dự án có rất nhiều file.
- Mở file kết quả bằng Microsoft Word, Excel và PowerPoint. Mới xem bằng LibreOffice.
- Thông báo của Windows trên máy thật, và việc bấm vào nó. Mới thử trọn vòng trên Linux với một chương trình nhận thông báo giả lập.

## Cách dùng thử

1. Tải bộ cài ở [trang Releases](https://github.com/PhucHuwu/Fuku/releases). Muốn thử bản mới hơn thì mở tab Actions, chọn lần chạy mới nhất của nhánh `main`, tải `fuku-installer` rồi giải nén.
2. Chạy file cài. Bộ cài chưa có chữ ký số nên nếu SmartScreen cảnh báo, chọn **More info** rồi **Run anyway**.
3. Mở Fuku, chọn tài khoản AI. Có gói Claude thì bấm nút cạnh **Gói Claude**; có API key thì dán vào rồi bấm **Kết nối**.
4. Mở thư mục dự án và nhắn điều bạn cần. Nội dung file mà AI đọc sẽ được gửi tới provider đã chọn, nên hãy bỏ thông tin nhạy cảm ra trước.
