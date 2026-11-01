import { AlertTriangle } from "lucide-react";
import { useEffect, useState } from "react";
import { Input } from "@/components/ui/Input";
import { Slider } from "@/components/ui/Slider";
import { Switch } from "@/components/ui/Switch";
import { BEHAVIOR } from "@/lib/strings";
import { useConfig } from "@/store/config";

/** 与 `src-tauri/src/store/schema.rs` 的钳制区间保持一致 */
const DELAY_MIN = 200;
const DELAY_MAX = 3000;
const STRIP_MIN = 4;
const STRIP_MAX = 24;
const CHARS_MIN = 200;
const CHARS_MAX = 50000;

export function Behavior() {
  const win = useConfig((s) => s.config.window);
  const clip = useConfig((s) => s.config.clipboard);
  const setWindowBehavior = useConfig((s) => s.setWindowBehavior);
  const patch = useConfig((s) => s.patch);

  // 字符上限允许边输边改，失焦/回车才提交并钳制，否则输一个 5 就被吃成 200
  const [charsDraft, setCharsDraft] = useState(String(clip.max_chars));
  useEffect(() => setCharsDraft(String(clip.max_chars)), [clip.max_chars]);

  const commitChars = () => {
    const n = Number(charsDraft);
    const next = Number.isFinite(n)
      ? Math.min(CHARS_MAX, Math.max(CHARS_MIN, Math.round(n)))
      : clip.max_chars;
    setCharsDraft(String(next));
    if (next !== clip.max_chars) {
      patch({ clipboard: { ...clip, max_chars: next } });
    }
  };

  return (
    <div className="flex max-w-[560px] flex-col gap-7">
      <section className="flex flex-col gap-3">
        <h2 className="text-section text-fg">{BEHAVIOR.windowTitle}</h2>

        <Switch
          checked={win.always_on_top}
          onChange={(v) => setWindowBehavior({ always_on_top: v })}
          label={BEHAVIOR.alwaysOnTop}
          hint={BEHAVIOR.alwaysOnTopHint}
        />

        <Switch
          checked={win.auto_hide}
          onChange={(v) => setWindowBehavior({ auto_hide: v })}
          label={BEHAVIOR.autoHide}
          hint={BEHAVIOR.autoHideHint}
        />

        {win.auto_hide ? (
          <div className="flex flex-col gap-4 rounded-panel border border-line bg-bg-surface p-3">
            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <span className="text-tiny text-fg-muted">{BEHAVIOR.autoHideDelay}</span>
                <span className="ml-auto font-mono text-micro text-fg-muted">
                  {win.auto_hide_delay_ms} {BEHAVIOR.autoHideDelayUnit}
                </span>
              </div>
              <Slider
                value={win.auto_hide_delay_ms}
                min={DELAY_MIN}
                max={DELAY_MAX}
                step={50}
                aria-label={BEHAVIOR.autoHideDelay}
                onValueChange={(v) => setWindowBehavior({ auto_hide_delay_ms: v })}
              />
              <p className="text-micro text-fg-subtle">{BEHAVIOR.autoHideDelayHint}</p>
            </div>

            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <span className="text-tiny text-fg-muted">{BEHAVIOR.autoHideStrip}</span>
                <span className="ml-auto font-mono text-micro text-fg-muted">
                  {win.auto_hide_strip_px} {BEHAVIOR.autoHideStripUnit}
                </span>
              </div>
              <Slider
                value={win.auto_hide_strip_px}
                min={STRIP_MIN}
                max={STRIP_MAX}
                step={1}
                aria-label={BEHAVIOR.autoHideStrip}
                onValueChange={(v) => setWindowBehavior({ auto_hide_strip_px: v })}
              />
              <p className="text-micro text-fg-subtle">{BEHAVIOR.autoHideStripHint}</p>
            </div>
          </div>
        ) : null}

        <p className="text-tiny text-fg-subtle">{BEHAVIOR.autoHideLimits}</p>
      </section>

      <section className="flex flex-col gap-3">
        <h2 className="text-section text-fg">{BEHAVIOR.clipboardTitle}</h2>

        <Switch
          checked={clip.watch}
          onChange={(v) => patch({ clipboard: { ...clip, watch: v } })}
          label={BEHAVIOR.watch}
          hint={BEHAVIOR.watchHint}
        />

        <Switch
          checked={clip.auto_translate}
          disabled={!clip.watch}
          onChange={(v) => patch({ clipboard: { ...clip, auto_translate: v } })}
          label={BEHAVIOR.autoTranslate}
          hint={BEHAVIOR.autoTranslateHint}
        />

        <div className="flex items-end gap-2">
          <div className="w-40">
            <Input
              type="number"
              label={BEHAVIOR.maxChars}
              min={CHARS_MIN}
              max={CHARS_MAX}
              value={charsDraft}
              onChange={(e) => setCharsDraft(e.target.value)}
              onBlur={commitChars}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  commitChars();
                  e.currentTarget.blur();
                }
              }}
            />
          </div>
          <span className="pb-1.5 text-tiny text-fg-subtle">{BEHAVIOR.maxCharsUnit}</span>
        </div>
        <p className="text-tiny text-fg-subtle">{BEHAVIOR.maxCharsHint}</p>

        <div className="flex items-start gap-2 rounded-panel border border-warn/30 bg-warn/8 p-2.5">
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0 text-warn" />
          <p className="text-tiny leading-relaxed text-warn">{BEHAVIOR.privacy}</p>
        </div>
      </section>
    </div>
  );
}
