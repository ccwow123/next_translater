import { AlertTriangle, KeyRound } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { ipc } from "@/lib/ipc";
import { LEGACY } from "@/lib/strings";
import { toast } from "@/components/ui/Toast";
import { useConfig } from "@/store/config";

/** 首次启动检测到旧配置时弹出；用户处理过就永不再弹 */
export function LegacyImportDialog() {
  const legacy = useConfig((s) => s.legacy);
  const setLegacy = useConfig((s) => s.setLegacy);

  if (!legacy) return null;

  const close = () => setLegacy(null);

  const dismiss = async () => {
    close();
    await ipc.configDismissLegacy().catch((e) => console.error(e));
  };

  const doImport = async (settingsOnly: boolean) => {
    await ipc
      .configImport({
        backends: [],
        import_settings: true,
        import_platforms: !settingsOnly,
      })
      .then((res) => {
        useConfig.setState({ config: res.config, dirty: false, legacy: null });
        toast.success(LEGACY.done(res.imported));
      })
      .catch((e) => toast.error(String(e)));
  };

  return (
    <Dialog
      open
      onClose={dismiss}
      title={LEGACY.title}
      description={LEGACY.desc}
      width="max-w-[560px]"
      footer={
        <>
          <Button size="sm" variant="ghost" onClick={dismiss}>
            {LEGACY.skip}
          </Button>
          <Button size="sm" variant="secondary" onClick={() => doImport(true)}>
            {LEGACY.importSettingsOnly}
          </Button>
          <Button size="sm" variant="primary" onClick={() => doImport(false)}>
            {LEGACY.importAll}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="flex items-center gap-1.5 rounded-control border border-line bg-bg-base px-2.5 py-1.5">
          <KeyRound className="size-3 text-fg-subtle" />
          <span className="text-tiny text-fg-subtle">{LEGACY.path}</span>
          <span className="min-w-0 flex-1 truncate font-mono text-micro text-fg-muted">
            {legacy.path}
          </span>
        </div>

        <ul className="divide-y divide-line overflow-hidden rounded-control border border-line">
          {legacy.fields.map((f) => (
            <li key={f.label} className="flex items-center gap-3 px-2.5 py-1.5 text-tiny">
              <span className="w-[92px] shrink-0 text-fg-subtle">{f.label}</span>
              <span className="min-w-0 flex-1 truncate text-fg">{f.value}</span>
            </li>
          ))}
        </ul>

        {legacy.platforms.length > 0 ? (
          <div className="overflow-hidden rounded-control border border-line">
            <div className="border-b border-line bg-bg-base/60 px-2.5 py-1.5 text-tiny font-medium text-fg-muted">
              OpenAI 平台 {legacy.platforms.length} 个
            </div>
            {legacy.platforms.map((p) => (
              <div key={p.name} className="flex items-center gap-2 px-2.5 py-1.5 text-tiny">
                <span className="w-[92px] shrink-0 truncate text-fg">{p.name}</span>
                <span className="min-w-0 flex-1 truncate font-mono text-micro text-fg-subtle">
                  {p.base_url}
                </span>
                <span className={p.has_key ? "text-success" : "text-fg-subtle"}>
                  {p.has_key ? "密钥已就绪" : LEGACY.noKey}
                </span>
              </div>
            ))}
          </div>
        ) : null}

        {legacy.undecryptable.length > 0 ? (
          <div className="flex items-start gap-2 rounded-control border border-warn/35 bg-warn/8 px-2.5 py-2">
            <AlertTriangle className="mt-0.5 size-3.5 shrink-0 text-warn" />
            <div className="min-w-0 text-tiny leading-relaxed text-warn">
              {LEGACY.cannotDecrypt}
              <div className="mt-1 font-mono text-micro text-warn/80">
                {legacy.undecryptable.join(", ")}
              </div>
            </div>
          </div>
        ) : null}
      </div>
    </Dialog>
  );
}
