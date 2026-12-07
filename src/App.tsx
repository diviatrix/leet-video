// Главное окно: плеер + таймлайн + список маркеров + очередь клипов.
// Поведение — docs/behavior.md → «Редактор».
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, convertFileSrc } from "./api";
import Timeline from "./Timeline";
import MarkerList from "./MarkerList";
import ClipQueue from "./ClipQueue";
import Settings from "./Settings";
import { IconIn, IconOut, IconScissors } from "./icons";
import type {
  Clip,
  ClipsFile,
  Config,
  Marker,
  ProjectDto,
  RenderProgress,
  RenderReport,
  Timeline as TimelineFile,
  TrackerStatus,
} from "./types";
import { basename, fmtHms, stem } from "./time";

export default function App() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [config, setConfig] = useState<Config | null>(null);
  const [project, setProject] = useState<ProjectDto | null>(null);
  const [videoSrc, setVideoSrc] = useState<string | null>(null);
  const [duration, setDuration] = useState(600);
  const [currentTime, setCurrentTime] = useState(0);
  const [viewStart, setViewStart] = useState(0);
  const [pxPerSec, setPxPerSec] = useState(5);
  const [selectedMarkerId, setSelectedMarkerId] = useState<string | null>(null);
  const [inPoint, setInPoint] = useState<number | null>(null);
  const [outPoint, setOutPoint] = useState<number | null>(null);
  const [currentFlag, setCurrentFlag] = useState<string>("");
  const [status, setStatus] = useState<TrackerStatus | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [rendering, setRendering] = useState(false);
  const [renderProgress, setRenderProgress] = useState<RenderProgress | null>(null);
  const [renderReport, setRenderReport] = useState<RenderReport | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [timelineHeight, setTimelineHeight] = useState(() => {
    const saved = Number(localStorage.getItem("timelineHeight"));
    return Number.isFinite(saved) && saved >= 80 ? saved : 180;
  });
  const [rightWidth, setRightWidth] = useState(() => {
    const saved = Number(localStorage.getItem("rightWidth"));
    return Number.isFinite(saved) && saved >= 300 ? saved : 420;
  });
  // Тогглы отображения таймлайна: флаги и тепловая карта APM.
  const [showFlags, setShowFlags] = useState(() => localStorage.getItem("showFlags") !== "0");
  const [showApm, setShowApm] = useState(() => localStorage.getItem("showApm") !== "0");

  const projectRef = useRef<ProjectDto | null>(null);
  projectRef.current = project;

  // Актуальные значения для обработчика клавиш (без перерегистрации).
  const stateRef = useRef({ currentTime, project });
  stateRef.current = { currentTime, project };

  const markers: Marker[] = project?.timeline?.markers ?? [];
  const clipsFile: ClipsFile = project?.clips ?? { version: 1, clips: [] };
  const flagsMap = useMemo(
    () => new Map((config?.flags ?? []).map((f) => [f.id, f])),
    [config],
  );

  // ---------------------------------------------------------------- старт
  useEffect(() => {
    api.getConfig().then((cfg) => {
      setConfig(cfg);
      setCurrentFlag(cfg.flags[0]?.id ?? "");
    });
    api.trackerStatus().then(setStatus).catch(() => {});
  }, []);

  // ---------------------------------------------------------------- события
  useEffect(() => {
    const unsubs: Array<Promise<() => void>> = [
      listen<TrackerStatus>("tracker-status", (e) => setStatus(e.payload)),
      listen<{ stem: string }>("timeline-updated", (e) => {
        // Трекер дописал маркеры — перечитываем таймлайн текущего проекта.
        const p = projectRef.current;
        if (!p || stem(p.timeline_path) !== e.payload.stem) return;
        api
          .loadTimeline(p.timeline_path)
          .then((tl) => {
            if (!tl) return;
            setProject((cur) =>
              cur
                ? {
                    ...cur,
                    timeline: tl,
                    known_marker_ids: tl.markers.map((m) => m.id),
                  }
                : cur,
            );
          })
          .catch(() => {});
      }),
      listen<RenderProgress>("render-progress", (e) => setRenderProgress(e.payload)),
      listen<{ text: string }>("tracker-notice", (e) => setNotice(e.payload.text)),
    ];
    return () => {
      unsubs.forEach((u) => u.then((un) => un()));
    };
  }, []);

  // ---------------------------------------------------------------- проект
  const openProject = useCallback(async (path: string) => {
    try {
      const dto = await api.loadProject(path);
      setProject(dto);
      setSelectedMarkerId(null);
      setInPoint(null);
      setOutPoint(null);
      setRenderReport(null);
      if (dto.video_path) {
        setVideoSrc(convertFileSrc(dto.video_path));
        setDuration(600);
      } else {
        setVideoSrc(null);
        setNotice("Видео не найдено — открыт только таймлайн");
      }
      const maxT = dto.timeline?.markers.reduce((m, x) => Math.max(m, x.t), 0) ?? 0;
      setDuration((d) => Math.max(dto.video_path ? d : 600, maxT * 1.2 || 600));
    } catch (e) {
      setNotice(String(e));
    }
  }, []);

  const openVideo = useCallback(async () => {
    const path = await api.pickFile("video");
    if (path) await openProject(path);
  }, [openProject]);

  // Файл, переданный аргументом запуска («открыть с помощью» / double-click).
  useEffect(() => {
    api
      .getStartupPath()
      .then((p) => {
        if (p) void openProject(p);
      })
      .catch(() => {});
  }, [openProject]);

  // Высота таймлайна запоминается между запусками.
  useEffect(() => {
    localStorage.setItem("timelineHeight", String(timelineHeight));
  }, [timelineHeight]);

  useEffect(() => {
    localStorage.setItem("rightWidth", String(rightWidth));
  }, [rightWidth]);

  useEffect(() => {
    localStorage.setItem("showFlags", showFlags ? "1" : "0");
    localStorage.setItem("showApm", showApm ? "1" : "0");
  }, [showFlags, showApm]);

  // ---------------------------------------------------------------- таймлайн
  const persistTimeline = useCallback(async (next: TimelineFile) => {
    const p = projectRef.current;
    if (!p) return;
    try {
      const merged = await api.saveTimeline(p.timeline_path, next, p.known_marker_ids);
      setProject((cur) =>
        cur
          ? {
              ...cur,
              timeline: merged,
              known_marker_ids: merged.markers.map((m) => m.id),
            }
          : cur,
      );
    } catch (e) {
      setNotice(String(e));
    }
  }, []);

  const withTimeline = useCallback(
    (fn: (tl: TimelineFile) => TimelineFile) => {
      const p = projectRef.current;
      if (!p) return;
      const base: TimelineFile =
        p.timeline ?? {
          version: 1,
          created: new Date().toISOString(),
          source: {
            kind: "recording",
            video_file: p.video_path ? basename(p.video_path) : null,
            stream_started_at: null,
            recording_started_at: null,
          },
          markers: [],
          apm: [],
        };
      void persistTimeline(fn(base));
    },
    [persistTimeline],
  );

  const addMarker = useCallback(
    (t: number, flagId: string) => {
      if (!flagId) return;
      withTimeline((tl) => ({
        ...tl,
        markers: [
          ...tl.markers,
          {
            id: crypto.randomUUID(),
            t,
            flag: flagId,
            note: "",
            updated: new Date().toISOString(),
          },
        ].sort((a, b) => a.t - b.t),
      }));
    },
    [withTimeline],
  );

  const moveMarker = useCallback(
    (id: string, t: number) => {
      withTimeline((tl) => ({
        ...tl,
        markers: tl.markers
          .map((m) => (m.id === id ? { ...m, t, updated: new Date().toISOString() } : m))
          .sort((a, b) => a.t - b.t),
      }));
    },
    [withTimeline],
  );

  const patchMarker = useCallback(
    (id: string, patch: Partial<Marker>) => {
      withTimeline((tl) => ({
        ...tl,
        markers: tl.markers.map((m) =>
          m.id === id ? { ...m, ...patch, updated: new Date().toISOString() } : m,
        ),
      }));
    },
    [withTimeline],
  );

  const deleteMarker = useCallback(
    (id: string) => {
      withTimeline((tl) => ({ ...tl, markers: tl.markers.filter((m) => m.id !== id) }));
    },
    [withTimeline],
  );

  // ---------------------------------------------------------------- клипы
  const persistClips = useCallback(async (clips: Clip[]) => {
    const p = projectRef.current;
    if (!p) return;
    const next: ClipsFile = { version: 1, clips };
    setProject((cur) => (cur ? { ...cur, clips: next } : cur));
    try {
      await api.saveClips(p.clips_path, next);
    } catch (e) {
      setNotice(String(e));
    }
  }, []);

  const addClip = useCallback(() => {
    const clips = projectRef.current?.clips?.clips ?? [];
    const inT = inPoint ?? Math.max(0, currentTime - 5);
    const outT = outPoint ?? Math.min(duration, currentTime + 5);
    if (outT <= inT) {
      setNotice("out должен быть позже in");
      return;
    }
    const clip: Clip = {
      id: crypto.randomUUID(),
      name: `clip_${clips.length + 1}`,
      in: inT,
      out: outT,
      crop: null,
      flag: null,
      enabled: true,
    };
    void persistClips([...clips, clip]);
    setInPoint(null);
    setOutPoint(null);
  }, [currentTime, duration, inPoint, outPoint, persistClips]);

  // ---------------------------------------------------------------- рендер
  const startRender = useCallback(async () => {
    const p = projectRef.current;
    if (!p?.video_path) {
      setNotice("Нет видео — рендер невозможен");
      return;
    }
    const queue = (p.clips?.clips ?? []).filter((c) => c.enabled);
    if (queue.length === 0) {
      setNotice("Очередь пуста");
      return;
    }
    setRendering(true);
    setRenderReport(null);
    setRenderProgress(null);
    try {
      const report = await api.renderClips(p.video_path, queue);
      setRenderReport(report);
      if (report.errors.length > 0) {
        setNotice(`Ошибки рендера: ${report.errors.map(([n]) => n).join(", ")}`);
      }
    } catch (e) {
      setNotice(String(e));
    } finally {
      setRendering(false);
      setRenderProgress(null);
    }
  }, []);

  // ---------------------------------------------------------------- видео
  const seek = useCallback((t: number) => {
    const video = videoRef.current;
    if (video) video.currentTime = t;
    setCurrentTime(t);
  }, []);

  // Статус медиаплеера в лог приложения: без этого «чёрный экран» диагностируется
  // вслепую (кадры декодируются? таймкод идёт?). См. docs/behavior.md.
  const logMedia = useCallback((event: string) => {
    const v = videoRef.current;
    if (!v) return;
    void api.logError(
      `media[${event}]: ${v.videoWidth}x${v.videoHeight} t=${v.currentTime.toFixed(2)} ` +
        `readyState=${v.readyState} networkState=${v.networkState} paused=${v.paused} ` +
        `err=${v.error?.code ?? "-"}`,
    );
  }, []);

  // Тик таймкода — раз в 2 секунды, чтобы видеть, идёт ли воспроизведение.
  const lastTickRef = useRef(0);

  const togglePlay = useCallback(() => {
    const video = videoRef.current;
    if (!video) return;
    if (video.paused) void video.play().catch((e) => void api.logError(`play(): ${String(e)}`));
    else video.pause();
  }, []);

  // Горячие клавиши редактора: I/O — границы клипа, Space — воспроизведение.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      switch (e.code) {
        case "KeyI":
          if (stateRef.current.project) setInPoint(stateRef.current.currentTime);
          break;
        case "KeyO":
          if (stateRef.current.project) setOutPoint(stateRef.current.currentTime);
          break;
        case "Space":
          e.preventDefault();
          togglePlay();
          break;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [togglePlay]);

  const statusText = !config
    ? "…"
    : !status
      ? "трекер запускается"
      : [
          status.obs_connected ? "OBS ✓" : "OBS ✗",
          status.recording ? `запись ${status.session_stem ?? ""}` : null,
          status.streaming ? `стрим ${status.session_stem ?? ""}` : null,
          status.hotkeys_supported
            ? status.hotkeys_active
              ? `хоткеи ✓ (${status.hotkeys_backend})`
              : "хоткеи ✗"
            : "хоткеи недоступны (нет системного хэндлера)",
          status.apm_active ? `APM ✓ (${status.apm_actions})` : null,
          status.markers_written > 0 ? `маркеров: ${status.markers_written}` : null,
        ]
          .filter(Boolean)
          .join(" · ");

  if (!config) return <div className="boot">Загрузка…</div>;

  // Визуальный индикатор трекинга: идёт запись в JSON (сессия записи/стрима OBS).
  const tracking = !!status && (status.recording || status.streaming);

  return (
    <div className={tracking ? "app tracking" : "app"}>
      <header className="topbar">
        <button onClick={openVideo}>Открыть видео</button>
        <button onClick={() => setSettingsOpen(true)}>Настройки</button>
        <button onClick={() => void api.pickFile("json").then((p) => { if (p) void openProject(p); })}>
          Открыть JSON
        </button>
        <span className="spacer" />
        <span className={"status " + (status?.obs_connected ? "ok" : "bad")} title={status?.error ?? ""}>
          {statusText}
        </span>
      </header>

      {notice && (
        <div className="notice" onClick={() => setNotice(null)}>
          {notice}
        </div>
      )}

      <div className="main">
        <div className="left">
          <video
            ref={videoRef}
            src={videoSrc ?? undefined}
            preload="auto"
            onLoadedMetadata={(e) => {
              const v = e.currentTarget;
              setDuration(v.duration || 600);
              logMedia("loadedmetadata");
              // Открываем видео сразу в воспроизведении; если политика
              // автоплея запретит — пользователь начнёт кликом/Space.
              void v
                .play()
                .then(() => logMedia("playing"))
                .catch((err) => {
                  void api.logError(`play() rejected: ${String(err)}`);
                  logMedia("play-rejected");
                });
            }}
            onCanPlay={() => logMedia("canplay")}
            onPlaying={() => logMedia("playing-event")}
            onStalled={() => logMedia("stalled")}
            onWaiting={() => logMedia("waiting")}
            onTimeUpdate={(e) => {
              const v = e.currentTarget;
              setCurrentTime(v.currentTime);
              const now = Date.now();
              if (now - lastTickRef.current > 2000) {
                lastTickRef.current = now;
                logMedia("tick");
              }
            }}
            onError={() => {
              logMedia("error");
              setNotice("Не удалось открыть видео: формат не поддерживается плеером");
            }}
            onClick={togglePlay}
          />
          <div
            className="timeline-grip"
            title="Потяните, чтобы изменить высоту таймлайна"
            onPointerDown={(e) => {
              const el = e.currentTarget;
              el.setPointerCapture(e.pointerId);
              const startY = e.clientY;
              const startH = timelineHeight;
              void api.logError(`grip: down y=${startY} h=${startH}`);
              const move = (ev: PointerEvent) => {
                const next = Math.min(500, Math.max(80, startH + (startY - ev.clientY)));
                setTimelineHeight(next);
              };
              const up = (ev: PointerEvent) => {
                el.releasePointerCapture(ev.pointerId);
                el.removeEventListener("pointermove", move);
                el.removeEventListener("pointerup", up);
                el.removeEventListener("pointercancel", up);
                void api.logError(`grip: up h=${timelineHeight}`);
              };
              el.addEventListener("pointermove", move);
              el.addEventListener("pointerup", up);
              el.addEventListener("pointercancel", up);
            }}
          >
            <span className="grip-bar" />
          </div>
          <div className="transport">
            <button onClick={togglePlay}>⏯</button>
            <span className="time">{fmtHms(currentTime)}</span>
            <span className="time dim">/ {fmtHms(duration)}</span>
            <span className="spacer" />
            <label>
              флаг:{" "}
              <select value={currentFlag} onChange={(e) => setCurrentFlag(e.target.value)}>
                {(config?.flags ?? []).map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.emoji} {f.name}
                  </option>
                ))}
              </select>
            </label>
            <button onClick={() => addMarker(currentTime, currentFlag)} disabled={!project}>
              🚩 флаг
            </button>
            <span className="spacer" />
            <button
              className="icon-btn-lg"
              title="In — начало клипа (клавиша I). Кроп задаётся отдельно, в очереди клипов"
              onClick={() => setInPoint(currentTime)}
              disabled={!project}
            >
              <IconIn />
            </button>
            <button
              className="icon-btn-lg"
              title="Out — конец клипа (клавиша O)"
              onClick={() => setOutPoint(currentTime)}
              disabled={!project}
            >
              <IconOut />
            </button>
            <button
              className="icon-btn-lg"
              title="Собрать клип из отрезка In→Out"
              onClick={addClip}
              disabled={!project}
            >
              <IconScissors />
            </button>
            <span className="time dim">
              in {inPoint !== null ? fmtHms(inPoint) : "—"} · out{" "}
              {outPoint !== null ? fmtHms(outPoint) : "—"}
            </span>
          </div>
          <div className="timeline-toggles">
            <span className="dim">показать:</span>
            <label>
              <input
                type="checkbox"
                checked={showFlags}
                onChange={(e) => setShowFlags(e.target.checked)}
              />
              Флаги
            </label>
            <label>
              <input
                type="checkbox"
                checked={showApm}
                onChange={(e) => setShowApm(e.target.checked)}
              />
              APM
            </label>
          </div>
          <Timeline
            height={timelineHeight}
            duration={duration}
            currentTime={currentTime}
            viewStart={viewStart}
            pxPerSec={pxPerSec}
            markers={markers}
            clips={clipsFile.clips}
            apm={project?.timeline?.apm ?? []}
            showFlags={showFlags}
            showApm={showApm}
            inPoint={inPoint}
            outPoint={outPoint}
            flags={flagsMap}
            selectedMarkerId={selectedMarkerId}
            onViewChange={(vs, pps) => {
              setViewStart(vs);
              setPxPerSec(pps);
            }}
            onSeek={seek}
            onMarkerMove={moveMarker}
            onSelectMarker={setSelectedMarkerId}
          />
        </div>

        <div className="right" style={{ width: rightWidth }}>
          <div
            className="sidebar-grip"
            title="Потяните, чтобы изменить ширину панели"
            onPointerDown={(e) => {
              const el = e.currentTarget;
              el.setPointerCapture(e.pointerId);
              const startX = e.clientX;
              const startW = rightWidth;
              const move = (ev: PointerEvent) => {
                setRightWidth(Math.min(720, Math.max(300, startW + (startX - ev.clientX))));
              };
              const up = (ev: PointerEvent) => {
                el.releasePointerCapture(ev.pointerId);
                el.removeEventListener("pointermove", move);
                el.removeEventListener("pointerup", up);
                el.removeEventListener("pointercancel", up);
              };
              el.addEventListener("pointermove", move);
              el.addEventListener("pointerup", up);
              el.addEventListener("pointercancel", up);
            }}
          >
            <span className="grip-bar-v" />
          </div>
          <MarkerList
            markers={markers}
            flags={config.flags}
            selectedId={selectedMarkerId}
            onSeek={seek}
            onSelect={setSelectedMarkerId}
            onPatch={patchMarker}
            onDelete={deleteMarker}
            onAdd={() => addMarker(currentTime, currentFlag)}
          />
          <ClipQueue
            clips={clipsFile.clips}
            rendering={rendering}
            progress={renderProgress}
            report={renderReport}
            onChange={persistClips}
            onRender={startRender}
            onCancel={() => void api.cancelRender()}
          />
        </div>
      </div>

      {settingsOpen && (
        <Settings
          config={config}
          onClose={(saved) => {
            setSettingsOpen(false);
            if (saved) {
              setConfig(saved);
              setCurrentFlag((cur) =>
                saved.flags.some((f) => f.id === cur) ? cur : (saved.flags[0]?.id ?? ""),
              );
            }
          }}
        />
      )}
    </div>
  );
}
