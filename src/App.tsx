import { useState } from "react";
import { LegacyImportDialog } from "@/components/LegacyImportDialog";
import { Sidebar } from "@/components/Sidebar";
import { StatusBar } from "@/components/StatusBar";
import { Toaster } from "@/components/ui/Toast";
import { PAGES, type PageKey } from "@/lib/nav";
import { BatchPage } from "@/pages/Batch";
import { EditorPage } from "@/pages/Editor";
import { SettingsPage } from "@/pages/settings/Settings";
import { TranslatePage } from "@/pages/Translate";

const TITLES: Record<PageKey, string> = Object.fromEntries(
  PAGES.map((p) => [p.key, p.hint]),
) as Record<PageKey, string>;

export default function App() {
  const [page, setPage] = useState<PageKey>("translate");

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

      <LegacyImportDialog />
      <StatusBar />
      <Toaster />
    </div>
  );
}
