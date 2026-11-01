import { useEffect } from "react";
import { ClipboardBridge } from "@/components/ClipboardBridge";
import { LegacyImportDialog } from "@/components/LegacyImportDialog";
import { Sidebar } from "@/components/Sidebar";
import { StatusBar } from "@/components/StatusBar";
import { Toaster } from "@/components/ui/Toast";
import { initBatchBridge } from "@/lib/batchBridge";
import { PAGES, type PageKey } from "@/lib/nav";
import { useWindowGeometry } from "@/lib/useWindowGeometry";
import { BatchPage } from "@/pages/Batch";
import { EditorPage } from "@/pages/Editor";
import { SettingsPage } from "@/pages/settings/Settings";
import { TranslatePage } from "@/pages/Translate";
import { useNav } from "@/store/nav";

const TITLES: Record<PageKey, string> = Object.fromEntries(
  PAGES.map((p) => [p.key, p.hint]),
) as Record<PageKey, string>;

export default function App() {
  const page = useNav((s) => s.page);
  const setPage = useNav((s) => s.goto);

  // 批量事件在全局订阅：任务在后台跑时，切到别的页面也要能收到结果
  useEffect(() => initBatchBridge(), []);

  // 记住窗口位置与尺寸（收起态的窄条不会被记录）
  useWindowGeometry();

  return (
    <div className="min-h-screen bg-bg-base text-fg">
      <Sidebar active={page} onChange={setPage} />

      <main className="flex h-screen flex-col pl-[84px]">
        <div className="flex min-h-0 flex-1 flex-col pb-7" key={page}>
          <div className="flex min-h-0 flex-1 flex-col animate-fadeUp">
            {page === "translate" ? <TranslatePage hint={TITLES.translate} /> : null}
            {page === "batch" ? <BatchPage hint={TITLES.batch} /> : null}
            {page === "editor" ? <EditorPage hint={TITLES.editor} /> : null}
            {page === "settings" ? <SettingsPage hint={TITLES.settings} /> : null}
          </div>
        </div>
      </main>

      <ClipboardBridge />
      <LegacyImportDialog />
      <StatusBar />
      <Toaster />
    </div>
  );
}
