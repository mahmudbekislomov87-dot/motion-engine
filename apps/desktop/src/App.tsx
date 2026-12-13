import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

type Panel = "media" | "effects" | "text";
type EngineStatus = { name: string; renderer: string; available: boolean; projectSchema: string };
type Layer = { id: number; name: string; kind: string; color: string };

const initialLayers: Layer[] = [];

function App() {
  const [activePanel, setActivePanel] = useState<Panel>("media");
  const [layers, setLayers] = useState(initialLayers);
  const [selectedLayer, setSelectedLayer] = useState(1);
  const [assistantOpen, setAssistantOpen] = useState(true);
  const [prompt, setPrompt] = useState("");
  const [engineStatus, setEngineStatus] = useState<EngineStatus | null>(null);
  const [bridgeError, setBridgeError] = useState(false);
  const [projectJson, setProjectJson] = useState(JSON.stringify({ schema_version: "0.2", name: "Untitled Project", composition: { width: 1920, height: 1080, fps: 30, duration_seconds: 10, layers: [] } }));
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [projectMessage, setProjectMessage] = useState("");
  const [previewImage, setPreviewImage] = useState<string | null>(null);
  const [previewTime, setPreviewTime] = useState(0);

  const saveCurrentProject = async () => {
    try {
      const path = projectPath ?? await save({
        title: "Save Motion Engine project",
        defaultPath: "Untitled.motionproj",
        filters: [{ name: "Motion Engine Project", extensions: ["motionproj"] }],
      });
      if (!path) return;
      const savedPath = await invoke<string>("save_project", { projectJson, filePath: path });
      setProjectPath(savedPath);
      setProjectMessage("Project saved");
    } catch (error) {
      setProjectMessage(String(error));
    }
  };

  const openProject = async () => {
    try {
      const selected = await open({
        title: "Open Motion Engine project",
        multiple: false,
        filters: [{ name: "Motion Engine Project", extensions: ["motionproj"] }],
      });
      if (!selected || Array.isArray(selected)) return;
      const loaded = await invoke<string>("load_project", { filePath: selected });
      const parsed = JSON.parse(loaded) as { name?: string };
      setProjectJson(loaded);
      const document = JSON.parse(loaded) as { composition?: { layers?: Array<{ id: string; kind: string; text?: string }> } };
      const loadedLayers = (document.composition?.layers ?? []).map((layer, index) => ({
        id: index + 1,
        name: layer.kind === "text" ? (layer.text || "Text layer") : "Shape layer",
        kind: layer.kind === "text" ? "Text" : "Shape",
        color: layer.kind === "text" ? "#8b7cff" : "#4b9d8d",
      }));
      setLayers(loadedLayers);
      setSelectedLayer(loadedLayers[0]?.id ?? 0);
      setProjectPath(selected);
      setProjectMessage(`Opened ${parsed.name ?? "project"}`);
    } catch (error) {
      setProjectMessage(String(error));
    }
  };

  const renderPreview = async () => {
    try {
      const fontPath = await open({ title: "Choose a font for preview", multiple: false, filters: [{ name: "Font", extensions: ["ttf", "otf"] }] });
      if (!fontPath || Array.isArray(fontPath)) return;
      const image = await invoke<string>("render_preview_frame", { projectJson, fontPath, timeSeconds: previewTime });
      setPreviewImage(image);
      setProjectMessage("Preview rendered");
    } catch (error) {
      setProjectMessage(String(error));
    }
  };

  useEffect(() => {
    let active = true;
    invoke<EngineStatus>("engine_status")
      .then((status) => { if (active) setEngineStatus(status); })
      .catch(() => { if (active) setBridgeError(true); });
    return () => { active = false; };
  }, []);

  const addLayer = (kind: "Text" | "Shape") => {
    const id = Math.max(0, ...layers.map((layer) => layer.id)) + 1;
    const layerId = `${kind.toLowerCase()}-${Date.now()}-${id}`;
    const next = JSON.parse(projectJson) as {
      name: string;
      composition: { width: number; height: number; fps: number; duration_seconds: number; layers: Array<Record<string, unknown>> };
    };
    const common = {
      id: layerId,
      start_seconds: 0,
      end_seconds: next.composition.duration_seconds,
      transform: { x: next.composition.width / 2, y: next.composition.height / 2, scale_x: 1, scale_y: 1, rotation_degrees: 0, opacity: 1 },
      animation: {},
      blend_mode: "normal",
      blur_radius: 0,
      glow_radius: 0,
    };
    const projectLayer = kind === "Text"
      ? { kind: "text", ...common, text: "New text", font_family: "Arial", font_size: 72, fill: { r: 1, g: 1, b: 1, a: 1 } }
      : { kind: "shape", ...common, shape: "rectangle", width: 320, height: 180, fill: { r: 0.45, g: 0.35, b: 0.95, a: 1 } };
    next.composition.layers.unshift(projectLayer);
    setProjectJson(JSON.stringify(next));
    const layer = {
      id,
      name: kind === "Text" ? "New text" : "New rectangle",
      kind,
      color: kind === "Text" ? "#8b7cff" : "#4b9d8d",
    };
    setLayers((current) => [layer, ...current]);
    setSelectedLayer(id);
  };

  return (
    <main className="studio">
      <header className="topbar">
        <div className="brand"><span className="brand-mark">M</span><span>motion engine <b>STUDIO</b></span></div>
        <div className="project-name"><span className="status-dot" /> Untitled Project <span className="muted">• Draft</span></div>
        <div className="top-actions">
          <button className="quiet-button" type="button" onClick={saveCurrentProject}>Save project</button>
          <button className="export-button" type="button" onClick={openProject}>Open project</button>
          <button className="icon-button" type="button" aria-label="Settings">⚙</button>
        </div>
      </header>

      <div className="workspace">
        <aside className="left-panel">
          <div className="panel-tabs">
            {(["media", "effects", "text"] as Panel[]).map((panel) => (
              <button key={panel} className={activePanel === panel ? "tab active" : "tab"} onClick={() => setActivePanel(panel)} type="button">
                {panel}
              </button>
            ))}
          </div>
          {activePanel === "media" && <section className="panel-content">
            <div className="section-heading"><span>PROJECT MEDIA</span><button type="button" className="small-plus" aria-label="Add media">+</button></div>
            <div className="empty-media"><div className="upload-icon">↑</div><b>Import your media</b><span>Video, audio, images and fonts</span><button type="button" className="outline-button">Browse files</button></div>
          </section>}
          {activePanel === "effects" && <section className="panel-content"><div className="section-heading">EFFECT LIBRARY</div><p className="muted small">Effects will appear here as the native effect system is connected.</p></section>}
          {activePanel === "text" && <section className="panel-content"><div className="section-heading">TEXT TOOLS</div><button className="wide-button" onClick={() => addLayer("Text")} type="button">＋ Add text layer</button></section>}
          <div className="left-footer"><span className="muted">LOCAL WORKSPACE</span><span className="local-indicator">● On device</span></div>
        </aside>

        <section className="center-workspace">
          <div className="viewer-toolbar"><span>COMPOSITION VIEWER</span><div><label className="muted">Time <input aria-label="Preview time in seconds" type="number" min="0" step="0.1" value={previewTime} onChange={(event) => setPreviewTime(Number(event.target.value))} style={{ width: 58, marginLeft: 5, background: "#22252e", color: "#eee", border: "1px solid #363a46", borderRadius: 4, padding: 4 }} /></label><button type="button" onClick={renderPreview} className="quiet-button">Render frame</button><span className="muted">1920 × 1080</span></div></div>
          <div className="viewer-area">
            <div className="viewer-frame">
              {previewImage ? <img src={previewImage} alt="Rendered composition frame" style={{ width: "100%", height: "100%", objectFit: "contain" }} /> : <div className="viewer-placeholder"><div className="play-symbol">▶</div><b>Composition preview</b><span>Choose a font and render a frame to preview your composition.</span></div>}
            </div>
          </div>
          <div className="transport">
            <div className="transport-buttons"><button type="button" aria-label="Go to start">|◀</button><button type="button" className="play-button" aria-label="Play">▶</button><button type="button" aria-label="Go to end">▶|</button></div>
            <span className="timecode">00:00:00:00</span><span className="muted">24 FPS</span>
          </div>
          <section className="timeline">
            <div className="timeline-header"><div className="section-heading">TIMELINE <span className="muted">· {layers.length} layers</span></div><div className="timeline-actions"><button type="button" onClick={() => addLayer("Text")}>＋ Text</button><button type="button" onClick={() => addLayer("Shape")}>＋ Shape</button></div></div>
            <div className="timeline-ruler"><span>00:00</span><span>00:02</span><span>00:04</span><span>00:06</span><span>00:08</span><span>00:10</span></div>
            <div className="timeline-body">
              <div className="layer-list">{layers.map((layer) => <button key={layer.id} type="button" onClick={() => setSelectedLayer(layer.id)} className={selectedLayer === layer.id ? "layer-row selected" : "layer-row"}><span className="layer-color" style={{ background: layer.color }} /><span>{layer.name}</span><small>{layer.kind}</small></button>)}</div>
              <div className="track-area">{layers.map((layer, index) => <div className="track-row" key={layer.id}><div className="clip" style={{ left: index === 0 ? "4%" : "1%", width: index === 0 ? "42%" : "65%", background: layer.color + "33", borderColor: layer.color }} /></div>)}<div className="playhead" /></div>
            </div>
          </section>
        </section>

        <aside className="right-panel">
          <div className="inspector-header"><span>INSPECTOR</span><button type="button" className="icon-button" onClick={() => setAssistantOpen((open) => !open)} title="Toggle AI assistant">✦</button></div>
          <div className="inspector-content">{selectedProjectLayer && <><div className="section-heading">LAYER</div><input aria-label="Layer name or text" value={selectedProjectLayer.kind === "text" ? String(selectedProjectLayer.text ?? "") : (layers.find((layer) => layer.id === selectedLayer)?.name ?? "Shape layer")} onChange={(event) => updateSelectedText(event.target.value)} disabled={selectedProjectLayer.kind !== "text"} /><div className="layer-edit-actions"><button type="button" onClick={addTransformKeyframes}>＋ Add keyframes at {previewTime.toFixed(2)}s</button><button type="button" onClick={deleteSelectedLayer}>Delete layer</button></div></>}<div className="section-heading">TRANSFORM</div><div className="property-grid"><label>Position X<input value="960" readOnly /></label><label>Position Y<input value="540" readOnly /></label><label>Scale X<input value="100%" readOnly /></label><label>Scale Y<input value="100%" readOnly /></label><label>Rotation<input value="0°" readOnly /></label><label>Opacity<input value="100%" readOnly /></label></div><p className="muted small">Property editing becomes active when the project model is connected.</p><div className="section-heading effects-heading">LAYER EFFECTS</div><div className="empty-effect">No effects applied</div></div>
          {assistantOpen && <div className="assistant-panel"><div className="assistant-title"><span className="sparkle">✦</span><b>AI Assistant</b><span className="beta">PREVIEW</span></div><p>Describe the motion design or edit you want. Connect an API provider to enable AI actions.</p><div className="assistant-prompt"><textarea value={prompt} onChange={(event) => setPrompt(event.target.value)} placeholder="Describe your video or an edit..." /><button type="button" disabled={!prompt.trim()} title="AI provider connection is not implemented yet">↑</button></div><button type="button" className="provider-button">Configure AI providers <span>→</span></button></div>}
        </aside>
      </div>
      <footer className="statusbar"><span>{projectMessage || (engineStatus?.available ? `${engineStatus.name} connected · ${engineStatus.renderer} · Schema ${engineStatus.projectSchema}` : bridgeError ? "Desktop bridge unavailable · open the Tauri app to connect the engine" : "Connecting to Motion Engine Core…")}</span><span>Local-first · No cloud account required</span></footer>
    </main>
  );
}

export default App;
