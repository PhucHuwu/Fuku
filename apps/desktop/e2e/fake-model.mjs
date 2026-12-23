// A scripted model server (OpenAI Chat Completions) that plays the part of the AI in the end-to-end test.
import { createServer } from "node:http";

export const KEY = "e2e-key";

const useCase = {
  tac_nhan: "Bệnh nhân",
  mo_ta: "Bệnh nhân chọn bác sĩ và giờ khám trên trang web.",
  tien_dieu_kien: "Bệnh nhân đã đăng nhập.",
  ket_qua: "Lịch khám được ghi nhận.",
  luong_chinh: "1. Bệnh nhân chọn bác sĩ.\n2. Hệ thống hiện các ca còn trống.\n3. Bệnh nhân chọn ca và xác nhận.",
  luong_thay_the: "2a. Không còn ca trống: hệ thống gợi ý ngày gần nhất.",
  quy_tac: "1. Mỗi ca khám dài 20 phút.\n2. Lịch chỉ được hủy trước 24 giờ.",
};

const SECTIONS = {
  "gioi-thieu": [{ muc_dich: "Mô tả yêu cầu của hệ thống đặt lịch khám.", pham_vi: "Gồm:\n- Đặt lịch\n- Hủy lịch", ds_thuat_ngu: [{ thuat_ngu: "Ca khám", giai_thich: "Khoảng thời gian 20 phút." }] }, ["TL1.1"], []],
  "tong-quan": [{ boi_canh: "Phòng khám đang nhận lịch qua điện thoại.", rang_buoc: "- Chạy trên trình duyệt", ds_vai_tro: [{ vai_tro: "Bệnh nhân", mo_ta_vai_tro: "Đặt và hủy lịch" }] }, ["TL1.1"], []],
  "phi-chuc-nang": [{ ds_nfr: [{ ma_nfr: "", nhom_nfr: "Hiệu năng", yeu_cau_nfr: "Trang đặt lịch mở trong 2 giây.", nguon_nfr: "" }, { ma_nfr: "", nhom_nfr: "Bảo mật", yeu_cau_nfr: "Chỉ bác sĩ phụ trách xem được hồ sơ.", nguon_nfr: "TL1.4" }] }, [], []],
};

const item = (title, summary, sources) => ({ id: "", title, summary, sources });
const OUTLINE = {
  groups: [
    { title: "Lịch khám", items: [item("Đặt lịch khám", "Bệnh nhân chọn bác sĩ và giờ khám.", ["TL1.2"]), item("Hủy lịch khám", "Bệnh nhân hủy lịch đã đặt.", ["TL1.3"])] },
    { title: "Nhắc lịch", items: [item("Nhắc lịch khám", "Hệ thống nhắn tin trước ngày khám.", [])] },
  ],
};
const QUESTIONS = {
  questions: [
    { text: "Bệnh nhân được hủy lịch trước giờ khám bao lâu?", why: "Biên bản nói 24 giờ, email nói 12 giờ.", options: ["24 giờ", "12 giờ"] },
    { text: "Tin nhắn nhắc lịch gửi qua kênh nào?", why: "Tài liệu chỉ nói có nhắc lịch.", options: ["SMS", "Zalo", "Email"] },
  ],
};

function text(content) {
  return typeof content === "string" ? content : (content ?? []).map((part) => part.text ?? "").join("\n");
}

/** What the AI does next: a tool call, or null when it is done. */
function next(messages) {
  const last = messages.findLastIndex((message) => message.role === "user");
  const request = text(messages[last].content);
  if (messages.slice(last).some((message) => message.role === "tool")) return null;
  const code = /check với code là "(\d+)"/.exec(request);
  if (code) return ["check", { code: code[1] }];
  const section = /section = "([^"]+)"/.exec(request)?.[1];
  if (section) {
    const [content, sources, assumptions] = SECTIONS[section] ?? [{ ...useCase }, ["TL1.2", "HD.1"], ["Bệnh nhân được đặt lịch trước tối đa 30 ngày."]];
    if (request.includes("Người dùng muốn sửa: ")) content.mo_ta += " Có gửi email xác nhận.";
    return ["save_section", { section, content, sources, assumptions }];
  }
  if (request.includes("Việc bây giờ: tìm")) return ["save_questions", QUESTIONS];
  if (request.includes("Việc bây giờ: lập")) return ["save_outline", OUTLINE];
  throw new Error(`unexpected request: ${request.slice(0, 300)}`);
}

export async function startFakeModel(delay) {
  const server = createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    if (request.headers.authorization !== `Bearer ${KEY}`) return response.writeHead(401).end("{}");
    if (request.url.endsWith("/models")) return response.end('{"object":"list","data":[{"id":"fake","object":"model"}]}');
    const body = JSON.parse(Buffer.concat(chunks).toString());
    await new Promise((resolve) => setTimeout(resolve, delay));
    const tools = (body.tools ?? []).map((tool) => tool.function.name);
    const call = tools.length > 0 ? next(body.messages) : null;
    const name = call && tools.find((tool) => tool.endsWith(call[0]));
    const delta = call
      ? { role: "assistant", tool_calls: [{ index: 0, id: `call_${body.messages.length}`, type: "function", function: { name, arguments: JSON.stringify(call[1]) } }] }
      : { role: "assistant", content: "Xong." };
    const chunk = (choice) => ({ id: "c", object: "chat.completion.chunk", created: 1, model: "fake", choices: [{ index: 0, ...choice }] });
    const events = [chunk({ delta, finish_reason: null }), { ...chunk({ delta: {}, finish_reason: call ? "tool_calls" : "stop" }), usage: { prompt_tokens: 10, completion_tokens: 5, total_tokens: 15 } }];
    response.writeHead(200, { "content-type": "text/event-stream" });
    response.end(`${events.map((event) => `data: ${JSON.stringify(event)}\n\n`).join("")}data: [DONE]\n\n`);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return { url: `http://127.0.0.1:${server.address().port}/v1`, stop: () => server.close() };
}
