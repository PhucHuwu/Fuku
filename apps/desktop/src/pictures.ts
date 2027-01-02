// Pictures that the user puts into a project.
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { t } from "./i18n";
import { clock, day } from "./logic";

function inBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    // What comes before the comma says what it is.
    reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
    reader.onerror = () => reject(new Error(t("Không đọc được ảnh vừa dán.")));
    reader.readAsDataURL(file);
  });
}

/** Keeps a picture from the clipboard as a file of the project, and returns its path there. */
export async function keepPicture(folder: string, picture: File): Promise<string> {
  const now = Date.now() / 1000;
  const name = t("Ảnh {0} {1}", day(now).replaceAll("/", "-"), clock(now).replace(":", "."));
  return api.pastePicture(folder, name, await inBase64(picture));
}

/** The same kinds as in `pictures.rs`. */
export const KINDS = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/** Lets the user choose pictures. They come into the project if they are not in it yet. Returns their paths there. */
export async function choosePictures(folder: string, take = api.attach): Promise<string[]> {
  const files = await open({ multiple: true, title: t("Chọn ảnh"), defaultPath: folder, filters: [{ name: t("Ảnh"), extensions: KINDS }] });
  const paths: string[] = [];
  for (const file of files ?? []) paths.push(await take(folder, file));
  return paths;
}
