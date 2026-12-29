import type { Failure, Settings } from "./api";

const ko = {
  appName: "집도리",
  minimize: "최소화",
  maximize: "최대화",
  close: "닫기",
  back: "뒤로",
  cancel: "취소",
  confirm: "확인",
  settings: "설정",

  dropHere: "파일이나 폴더를 여기에 놓으세요",
  dropNow: "놓으면 바로 시작해요",
  compress: "압축하기",
  extract: "압축 풀기",
  chooseFiles: "파일 고르기",
  chooseFolders: "폴더 고르기",
  recent: "최근에 연 파일",
  clearRecent: "목록 지우기",
  askDefault: "압축 파일을 더블클릭하면 집도리로 열까요?",
  askDefaultYes: "Windows 설정 열기",
  askDefaultNo: "괜찮아요",

  opening: "여는 중이에요",
  searchFiles: "파일 이름 검색",
  name: "이름",
  size: "크기",
  modified: "수정한 날짜",
  extractAll: "모두 풀기",
  extractSelected: "선택한 {n}개 풀기",
  extractElsewhere: "다른 위치에 풀기",
  fileCount: "파일 {n}개, {size}",
  selectedCount: "{n}개 선택, {size}",
  emptyFolder: "빈 폴더예요",
  noResults: "“{q}”에 맞는 파일이 없어요",
  encoding: "파일 이름이 깨져 보이면",
  encodingAuto: "자동 감지",
  korean: "한국어",
  japanese: "일본어",
  chineseSimplified: "중국어 간체",
  chineseTraditional: "중국어 번체",
  locked: "암호로 잠긴 파일",
  openedCopy: "임시 사본을 열었어요. 고친 내용은 압축 파일에 저장되지 않아요.",
  runTitle: "이 파일을 실행할까요?",
  runBody: "{name} 파일은 컴퓨터에서 실행되는 프로그램이에요. 믿을 수 있는 곳에서 받은 파일만 실행하세요.",
  run: "실행하기",

  itemsToCompress: "{name} 압축하기",
  itemsToCompressMany: "{name} 외 {n}개 압축하기",
  fileName: "파일 이름",
  location: "저장할 곳",
  change: "바꾸기",
  format: "형식",
  formatZip: "어디서나 열 수 있어요.",
  format7z: "더 작게 줄어들지만, 받는 사람에게 압축 프로그램이 필요해요.",
  formatTarGz: "리눅스와 맥에서 많이 써요. 암호는 걸 수 없어요.",
  level: "압축 정도",
  fast: "빠르게",
  normal: "보통",
  small: "작게",
  password: "암호",
  passwordOptional: "비워 두면 암호 없이 만들어요",
  showPassword: "암호 보기",
  zipPasswordNote: "Windows 탐색기로는 열리지 않을 수 있어요. 받는 사람도 압축 프로그램으로 풀어야 해요.",
  zipPasswordAscii: "ZIP 암호에는 영문, 숫자, 기호만 쓸 수 있어요. 한글 암호를 쓰려면 7Z를 고르세요.",
  sevenPasswordNote: "파일 이름까지 함께 숨겨요.",

  extracting: "압축을 푸는 중",
  compressing: "압축하는 중",
  extracted: "압축을 풀었어요",
  compressed: "압축했어요",
  cancelled: "취소했어요",
  cancelling: "취소하는 중",
  someFailed: "일부를 끝내지 못했어요",
  allFailed: "끝내지 못했어요",
  preparing: "준비하는 중",
  openFolder: "폴더 열기",
  waiting: "대기 중",
  done: "완료",
  running: "진행 중",

  passwordTitle: "암호를 입력하세요",
  passwordFor: "{name} 파일이 암호로 잠겨 있어요.",
  passwordWrong: "암호가 맞지 않아요. 다시 입력해 주세요.",
  unlock: "잠금 풀기",
  conflictTitle: "같은 이름의 파일이 있어요",
  conflictOld: "있던 파일",
  conflictNew: "새 파일",
  keepBoth: "둘 다 보관",
  overwrite: "덮어쓰기",
  skip: "건너뛰기",
  applyAll: "남은 파일에도 똑같이 하기",

  doubleClick: "압축 파일을 더블클릭하면",
  doubleClickShow: "내용 보기",
  doubleClickExtract: "바로 풀기",
  openAfter: "끝나면 폴더 열기",
  keepRecent: "최근에 연 파일 기억하기",
  autoUpdate: "자동으로 업데이트 받기",
  autoUpdateNote: "하루에 한 번 확인해요. 설치는 직접 누를 때만 해요.",
  language: "언어",
  languageAuto: "Windows 설정 따르기",
  defaultApp: "기본 압축 프로그램",
  defaultAppNote: "Windows 설정에서 집도리를 고르세요.",
  open: "열기",
  version: "버전 {v}",
  licenses: "MIT 라이선스로 공개된 오픈소스예요. 압축 엔진으로 7-Zip을 써요.",
  support: "문의하기",
  source: "소스 코드",
  updateReady: "새 버전 {v}을 받았어요",
  updateNow: "다시 시작하여 업데이트",

  errors: {
    unsupported: "압축 파일이 아니거나 지원하지 않는 형식이에요.",
    damaged: "압축 파일이 손상되었어요. 다시 받아 보세요.",
    passwordRequired: "암호가 필요해요.",
    wrongPassword: "암호가 맞지 않아요.",
    passwordNotAscii: "ZIP 암호에는 영문, 숫자, 기호만 쓸 수 있어요.",
    diskFull: "저장 공간이 부족해요. 공간을 비우고 다시 시도하세요.",
    inUse: "다른 프로그램이 파일을 쓰고 있어요. 그 프로그램을 닫고 다시 시도하세요.",
    notFound: "파일이나 폴더를 찾을 수 없어요. 옮기거나 지웠는지 확인하세요.",
    denied: "이 위치에 접근할 권한이 없어요. 다른 폴더를 골라 보세요.",
    io: "파일을 읽거나 쓰지 못했어요.",
    engine: "압축 엔진을 불러오지 못했어요. 집도리를 다시 설치하세요.",
    badName: "파일 이름에 쓸 수 없는 글자가 있어요.",
    noProgram: "이 파일을 열 프로그램이 없어요.",
    busy: "진행 중인 작업이 끝난 뒤 다시 시도하세요.",
    updateBusy: "압축 작업이 끝난 뒤 업데이트할 수 있어요.",
    updateFailed: "업데이트를 설치하지 못했어요. 나중에 다시 시도하세요.",
    itemsWrongPassword: "암호가 맞지 않아 파일 {n}개를 풀지 못했어요.",
    itemsDamaged: "손상된 파일 {n}개를 풀지 못했어요. 나머지는 풀었어요.",
    itemsUnsupported: "지원하지 않는 방식으로 압축된 파일 {n}개를 풀지 못했어요.",
    itemsUnsafe: "폴더 밖에 저장하려는 위험한 파일 {n}개를 막았어요.",
    failed: "알 수 없는 문제가 생겼어요.",
  } as Record<string, string>,
};

const en: typeof ko = {
  appName: "Zipdori",
  minimize: "Minimize",
  maximize: "Maximize",
  close: "Close",
  back: "Back",
  cancel: "Cancel",
  confirm: "OK",
  settings: "Settings",

  dropHere: "Drop files or folders here",
  dropNow: "Let go to start",
  compress: "Compress",
  extract: "Extract",
  chooseFiles: "Choose files",
  chooseFolders: "Choose folders",
  recent: "Recently opened",
  clearRecent: "Clear list",
  askDefault: "Open archives with Zipdori when you double-click them?",
  askDefaultYes: "Open Windows settings",
  askDefaultNo: "No thanks",

  opening: "Opening",
  searchFiles: "Search file names",
  name: "Name",
  size: "Size",
  modified: "Modified",
  extractAll: "Extract all",
  extractSelected: "Extract {n} selected",
  extractElsewhere: "Extract somewhere else",
  fileCount: "{n} files, {size}",
  selectedCount: "{n} selected, {size}",
  emptyFolder: "This folder is empty",
  noResults: "No files match “{q}”",
  encoding: "Names look wrong?",
  encodingAuto: "Detect automatically",
  korean: "Korean",
  japanese: "Japanese",
  chineseSimplified: "Chinese (Simplified)",
  chineseTraditional: "Chinese (Traditional)",
  locked: "Password protected",
  openedCopy: "Opened a temporary copy. Changes are not saved to the archive.",
  runTitle: "Run this file?",
  runBody: "{name} is a program that runs on your computer. Only run files from sources you trust.",
  run: "Run",

  itemsToCompress: "Compress {name}",
  itemsToCompressMany: "Compress {name} and {n} more",
  fileName: "File name",
  location: "Save to",
  change: "Change",
  format: "Format",
  formatZip: "Opens almost anywhere.",
  format7z: "Smaller files, but the recipient needs an archive program.",
  formatTarGz: "Common on Linux and Mac. Cannot have a password.",
  level: "Compression",
  fast: "Faster",
  normal: "Normal",
  small: "Smaller",
  password: "Password",
  passwordOptional: "Leave empty for no password",
  showPassword: "Show password",
  zipPasswordNote: "Windows Explorer may not open it. The recipient needs an archive program too.",
  zipPasswordAscii: "ZIP passwords can only use English letters, numbers and symbols. Choose 7Z for other characters.",
  sevenPasswordNote: "File names are hidden as well.",

  extracting: "Extracting",
  compressing: "Compressing",
  extracted: "Extracted",
  compressed: "Compressed",
  cancelled: "Cancelled",
  cancelling: "Cancelling",
  someFailed: "Some items could not be finished",
  allFailed: "Could not finish",
  preparing: "Getting ready",
  openFolder: "Open folder",
  waiting: "Waiting",
  done: "Done",
  running: "In progress",

  passwordTitle: "Enter the password",
  passwordFor: "{name} is password protected.",
  passwordWrong: "That password is not correct. Try again.",
  unlock: "Unlock",
  conflictTitle: "A file with this name already exists",
  conflictOld: "Existing file",
  conflictNew: "New file",
  keepBoth: "Keep both",
  overwrite: "Overwrite",
  skip: "Skip",
  applyAll: "Do the same for the rest",

  doubleClick: "Double-clicking an archive",
  doubleClickShow: "Shows contents",
  doubleClickExtract: "Extracts it",
  openAfter: "Open the folder when finished",
  keepRecent: "Remember recently opened files",
  autoUpdate: "Download updates automatically",
  autoUpdateNote: "Checks once a day. Installs only when you choose to.",
  language: "Language",
  languageAuto: "Same as Windows",
  defaultApp: "Default archive program",
  defaultAppNote: "Choose Zipdori in Windows settings.",
  open: "Open",
  version: "Version {v}",
  licenses: "Open source under the MIT license. Uses 7-Zip as its engine.",
  support: "Get help",
  source: "Source code",
  updateReady: "Version {v} is ready",
  updateNow: "Restart to update",

  errors: {
    unsupported: "This is not an archive, or the format is not supported.",
    damaged: "The archive is damaged. Try downloading it again.",
    passwordRequired: "A password is needed.",
    wrongPassword: "That password is not correct.",
    passwordNotAscii: "ZIP passwords can only use English letters, numbers and symbols.",
    diskFull: "Not enough disk space. Free some space and try again.",
    inUse: "Another program is using the file. Close it and try again.",
    notFound: "The file or folder was not found. Check whether it was moved or deleted.",
    denied: "You do not have access to this location. Try another folder.",
    io: "The file could not be read or written.",
    engine: "The archive engine could not be loaded. Reinstall Zipdori.",
    badName: "The file name contains characters that cannot be used.",
    noProgram: "No program is set up to open this file.",
    busy: "Try again when the current task is finished.",
    updateBusy: "You can update when the current tasks are finished.",
    updateFailed: "The update could not be installed. Try again later.",
    itemsWrongPassword: "{n} files were not extracted because the password is wrong.",
    itemsDamaged: "{n} damaged files were not extracted. The rest are fine.",
    itemsUnsupported: "{n} files use a compression method that is not supported.",
    itemsUnsafe: "Blocked {n} unsafe files that tried to save outside the folder.",
    failed: "Something went wrong.",
  },
};

type Key = Exclude<keyof typeof ko, "errors">;
type Params = Record<string, string | number>;

let system: "ko" | "en" = "ko";
const current = $state<{ language: "ko" | "en" }>({ language: system });

export const setSystemLanguage = (korean: boolean) => (system = korean ? "ko" : "en");

export function setLanguage(l: Settings["language"]) {
  current.language = l === "auto" ? system : l;
  document.documentElement.lang = current.language;
}

export const locale = () => current.language;

const fill = (s: string, params: Params) => s.replace(/\{(\w+)\}/g, (_, k) => String(params[k] ?? ""));

export function t(key: Key, params: Params = {}): string {
  return fill((current.language === "ko" ? ko : en)[key], params);
}

export function errorText(f: Failure): string {
  const table = (current.language === "ko" ? ko : en).errors;
  const text = fill(table[f.code] ?? table.failed, { n: f.detail ?? "" });
  return ["io", "failed", "engine"].includes(f.code) && f.detail ? `${text} (${f.detail})` : text;
}

export function formatSize(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (bytes >= 1024 && i < units.length - 1) {
    bytes /= 1024;
    i++;
  }
  return `${bytes.toLocaleString(current.language, { maximumFractionDigits: i && bytes < 100 ? 1 : 0 })} ${units[i]}`;
}

export function formatDate(ms: number | null): string {
  if (ms === null) return "";
  return new Date(ms).toLocaleString(current.language === "ko" ? "ko-KR" : "en-US", {
    timeZone: "Asia/Seoul",
    dateStyle: "medium",
    timeStyle: "short",
  });
}
