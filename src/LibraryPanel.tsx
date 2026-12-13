import { expectArray, reportError } from "./errors";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button, EmptyState, IconButton, ItemRow, Panel, PanelBody, PanelHead } from "./ui/kit";
import { api } from "./api";
import type { TFn } from "./i18n";
import type { AssetItem } from "./types";
import { useFileDrop } from "./useFileDrop";

interface Props {
  t: TFn;
  onNotice: (message: string) => void;
}

function fmtSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${bytes} B`;
}

export default function LibraryPanel({ t, onNotice }: Props) {
  const [assets, setAssets] = useState<AssetItem[]>([]);
  const rootRef = useRef<HTMLDivElement>(null);
  const reload = useCallback(() => {
    api
      .libraryList()
      .then((v) => setAssets(expectArray(v)))
      .catch((err) => {
        reportError(err);
        setAssets([]);
      });
  }, []);
  useEffect(() => {
    reload();
  }, [reload]);
  const importPaths = useCallback(
    (paths: string[]) => {
      let chain = Promise.resolve<AssetItem | null>(null);
      for (const src of paths) {
        chain = chain.then(() => api.libraryImport(src));
      }
      chain
        .then((item) => {
          if (item) reload();
        })
        .catch((e) => onNotice(String(e)));
    },
    [onNotice, reload],
  );
  useFileDrop(rootRef, (paths) => importPaths(paths));
  const importAs = (kind: "image" | "audio" | "video") => {
    void api
      .pickFile(kind)
      .then((src) => (src ? api.libraryImport(src) : null))
      .then((item) => {
        if (item) reload();
      })
      .catch((e) => onNotice(String(e)));
  };
  const remove = (name: string) => {
    void api
      .libraryDelete(name)
      .then((v) => setAssets(expectArray(v)))
      .catch((e) => onNotice(String(e)));
  };
  return (
    <Panel ref={rootRef}>
      <PanelHead>
        <span>{t("library.title", assets.length)}</span>
        <Button onClick={() => importAs("image")}>{t("library.import_image")}</Button>
        <Button onClick={() => importAs("audio")}>{t("library.import_audio")}</Button>
        <Button onClick={() => importAs("video")}>{t("library.import_video")}</Button>
      </PanelHead>
      <PanelBody>
        {assets.length === 0 && <EmptyState>{t("library.empty")}</EmptyState>}
        {assets.map((a) => (
          <ItemRow
            key={a.name}
            draggable
            onDragStart={(e) => {
              e.dataTransfer.setData(
                "application/x-leet-asset",
                JSON.stringify({ name: a.name, kind: a.kind, path: a.path }),
              );
            }}
          >
            <span className="dim">{a.kind}</span>
            <span className="asset-name" title={a.name}>
              {a.name}
            </span>
            <span className="dim">{fmtSize(a.size)}</span>
            <IconButton title={t("library.delete")} onClick={() => remove(a.name)}>
              ✕
            </IconButton>
          </ItemRow>
        ))}
      </PanelBody>
    </Panel>
  );
}
