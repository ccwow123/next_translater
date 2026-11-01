import type { BatchStatus } from "@/lib/types";
import { useBatch } from "@/store/batch";
import { onEvent } from "./events";

interface FileEvt {
  job: number;
  index: number;
  path?: string;
  status: BatchStatus;
  message: string;
}

let attached = false;

/**
 * 批量事件在 App 层订阅一次，而不是在批量页里订阅。
 * 页面会被条件渲染卸载，任务却还在后台跑；订阅挂在页面上就会漏掉
 * 进度 / 完成 / 报错事件，切回来只能看到停住不动的旧状态。
 */
export function initBatchBridge(): () => void {
  if (attached) return () => undefined;
  attached = true;

  const offFile = onEvent<FileEvt>("batch://file", (e) => {
    useBatch.getState().onFile(e.job, e.index, e.path ?? "", e.status, e.message);
  });
  const offProgress = onEvent<{ job: number; done: number; total: number }>(
    "batch://progress",
    (e) => useBatch.getState().onProgress(e.job, e.done, e.total),
  );
  const offReport = onEvent<{ job: number; path: string; summary: string }>(
    "batch://report",
    (e) => useBatch.getState().onReport(e.job, e.path, e.summary),
  );
  const offError = onEvent<{ job: number; message: string }>("batch://error", (e) =>
    useBatch.getState().onError(e.job, e.message),
  );

  return () => {
    attached = false;
    offFile();
    offProgress();
    offReport();
    offError();
  };
}
