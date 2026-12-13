import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

type Panel = "media" | "effects" | "text";
type EngineStatus = { name: string; renderer: string; available: boolean; projectSchema: string };
type Layer = { id: number; name: string; kind: "Text" | "Shape" | "Image" | "Video" | "Audio"; color: string };
type TransformKey = "x" | "y" | "scale_x" | "scale_y" | "rotation_degrees" | "opacity";
type ProjectLayer = Record<string, any> & { kind: "text" | "shape" | "image" | "video" | "audio"; transform?: Record<string, number> };
type MediaAsset = { id: string; name: string; relative_path: string; kind: "image" | "video" | "audio" | "font"; size_bytes: number; pixel_width?: number; pixel_height?: number; duration_seconds?: number };
type RenderJob = { id: string; status: "queued" | "running" | "completed" | "failed" | "cancelled" | "interrupted"; stage: string; progress: number; current: number; total: number; output_path: string; message: string };
type AiProviderKind = "gemini" | "anthropic" | "open_ai_compatible";
type AiCapability = "text" | "vision" | "structured_output" | "tool_use" | "long_context";
type AiModel = { id: string; enabled: boolean; capabilities: AiCapability[]; input_price_micros_per_million: number; output_price_micros_per_million: number; pricing_configured: boolean };
type AiRouteRequest = { task: "text_planning" | "structured_project_edit"; input_tokens: number; expected_output_tokens: number };
type AiTextTaskResult = { text: string; provider_id: string; model_id: string; input_tokens: number | null; output_tokens: number | null; estimated_cost_micros: number; usage_estimated: boolean; billing_note: string | null };
type AiEditPreview = { project_json: string; summary: string; changes: string[]; affected_layer_ids: string[] };
type AiProvider = { id: string; kind: AiProviderKind; display_name: string; endpoint: string | null; enabled: boolean; priority: number; allow_fallback: boolean; paid_requests_approved: boolean; monthly_budget_micros: number | null; monthly_spend_micros: number; credential_configured: boolean; models: AiModel[] };
const AI_CAPABILITIES: AiCapability[] = ["text", "vision", "structured_output", "tool_use", "long_context"];


const initialProject = {
  schema_version: "0.2",
  name: "Untitled Project",
  composition: { width: 1920, height: 1080, fps: 30, duration_seconds: 10, layers: [] as ProjectLayer[] },
};

function App() {
  const [activePanel, setActivePanel] = useState<Panel>("media");
  const [layers, setLayers] = useState<Layer[]>([]);
  const [selectedLayer, setSelectedLayer] = useState(0);
  const [assistantOpen, setAssistantOpen] = useState(true);
  const [prompt, setPrompt] = useState("");
  const [aiProviders, setAiProviders] = useState<AiProvider[]>([]);
  const [providerSettingsOpen, setProviderSettingsOpen] = useState(false);
  const [providerId, setProviderId] = useState("gemini-main");
  const [providerKind, setProviderKind] = useState<AiProviderKind>("gemini");
  const [providerName, setProviderName] = useState("Google Gemini");
  const [providerEndpoint, setProviderEndpoint] = useState("");
  const [providerModel, setProviderModel] = useState("");
  const [providerApiKey, setProviderApiKey] = useState("");
  const [providerCapabilities, setProviderCapabilities] = useState<AiCapability[]>(["text", "structured_output"]);
  const [providerPriority, setProviderPriority] = useState("1");
  const [providerInputPrice, setProviderInputPrice] = useState("0");
  const [providerOutputPrice, setProviderOutputPrice] = useState("0");
  const [providerPricingConfigured, setProviderPricingConfigured] = useState(false);
  const [providerMonthlyBudget, setProviderMonthlyBudget] = useState("0");
  const [providerEnabled, setProviderEnabled] = useState(true);
  const [providerPaidApproved, setProviderPaidApproved] = useState(false);
  const [providerFallback, setProviderFallback] = useState(false);
  const [providerMessage, setProviderMessage] = useState("");
  const [providerBusy, setProviderBusy] = useState(false);
  const [aiBusy, setAiBusy] = useState(false);
  const [aiResponse, setAiResponse] = useState<AiTextTaskResult | null>(null);
  const [aiPreview, setAiPreview] = useState<AiEditPreview | null>(null);
  const [aiPlanError, setAiPlanError] = useState("");
  const [aiPreviewImage, setAiPreviewImage] = useState<string | null>(null);
  const [aiPreviewBusy, setAiPreviewBusy] = useState(false);

  const [engineStatus, setEngineStatus] = useState<EngineStatus | null>(null);
  const [bridgeError, setBridgeError] = useState(false);
  const [projectJson, setProjectJson] = useState(JSON.stringify(initialProject));
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [mediaAssets, setMediaAssets] = useState<MediaAsset[]>([]);
  const [audioWaveform, setAudioWaveform] = useState<number[]>([]);
  const [audioWaveformSource, setAudioWaveformSource] = useState<string | null>(null);
  const [projectMessage, setProjectMessage] = useState("");
  const [renderJobs, setRenderJobs] = useState<RenderJob[]>([]);
  const [exportQuality, setExportQuality] = useState("standard");
  const [previewImage, setPreviewImage] = useState<string | null>(null);
  const [previewTime, setPreviewTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [playbackSettings, setPlaybackSettings] = useState<{ fontPath: string; ffmpegPath: string | null } | null>(null);
  const [playbackStatus, setPlaybackStatus] = useState("Stopped");
  const frameCache = useRef(new Map<string, string>());
  const frameRequests = useRef(new Map<string, Promise<string>>());
  const playbackRun = useRef(0);
  const [undoStack, setUndoStack] = useState<string[]>([]);
  const [redoStack, setRedoStack] = useState<string[]>([]);

  const document = useMemo(() => {
    try { return JSON.parse(projectJson) as typeof initialProject; }
    catch { return initialProject; }
  }, [projectJson]);
  const duration = document.composition.duration_seconds || 10;
  const selectedIndex = layers.findIndex((layer) => layer.id === selectedLayer);
  const selectedProjectLayer = document.composition.layers[selectedIndex] ?? null;
  const selectedTransform: Record<string, number> = selectedProjectLayer?.transform ?? {};
  const selectedKeyframes = useMemo(() => {
    if (!selectedProjectLayer) return [] as Array<{ property: TransformKey; time: number; value: number; easing: string }>;
    const animation = (selectedProjectLayer.animation ?? {}) as Record<string, { keyframes?: Array<{ time_seconds: number; value: number; easing?: string }> }>;
    return (["x", "y", "scale_x", "scale_y", "rotation_degrees", "opacity"] as TransformKey[])
      .flatMap((property) => (animation[property]?.keyframes ?? []).map((frame) => ({
        property, time: frame.time_seconds, value: frame.value, easing: frame.easing ?? "linear",
      })))
      .sort((left, right) => left.time - right.time || left.property.localeCompare(right.property));
  }, [selectedProjectLayer]);

  useEffect(() => {
    void invoke<AiProvider[]>("list_ai_providers")
      .then(setAiProviders)
      .catch((error) => setProviderMessage(`Provider settings unavailable: ${String(error)}`));
  }, []);

  useEffect(() => {
    if (!projectPath) return;
    void invoke<RenderJob[]>("restore_render_queue", { projectPath }).then(setRenderJobs)
      .catch((error) => setProjectMessage(`Could not restore render queue: ${String(error)}`));
  }, [projectPath]);

  useEffect(() => {
    if (!renderJobs.some((job) => ["queued", "running"].includes(job.status))) return;
    const timer = window.setInterval(() => {
      void invoke<RenderJob[]>("list_render_jobs").then(setRenderJobs)
        .catch((error) => setProjectMessage(`Render queue status error: ${String(error)}`));
    }, 500);
    return () => window.clearInterval(timer);
  }, [renderJobs.some((job) => ["queued", "running"].includes(job.status))]);

  const cancelRender = async (jobId: string) => {
    try { await invoke<boolean>("cancel_render_job", { jobId }); setRenderJobs(await invoke<RenderJob[]>("list_render_jobs")); }
    catch (error) { setProjectMessage(String(error)); }
  };
  const moveRender = async (jobId: string, direction: number) => {
    try { await invoke<boolean>("move_render_job", { jobId, direction }); setRenderJobs(await invoke<RenderJob[]>("list_render_jobs")); }
    catch (error) { setProjectMessage(String(error)); }
  };
  const removeRender = async (jobId: string) => {
    try { await invoke<boolean>("remove_render_job", { jobId }); setRenderJobs(await invoke<RenderJob[]>("list_render_jobs")); }
    catch (error) { setProjectMessage(String(error)); }
  };
  const requeueRender = async (jobId: string) => {
    try {
      const nextId = await invoke<string>("requeue_render_job", { jobId });
      setRenderJobs(await invoke<RenderJob[]>("list_render_jobs"));
      setProjectMessage(`Render requeued from frame 1: ${nextId}`);
    } catch (error) { setProjectMessage(String(error)); }
  };


  const resetProviderForm = () => {
    setProviderId("gemini-main"); setProviderKind("gemini"); setProviderName("Google Gemini");
    setProviderEndpoint(""); setProviderModel(""); setProviderApiKey("");
    setProviderCapabilities(["text", "structured_output"]); setProviderPriority("1");
    setProviderInputPrice("0"); setProviderOutputPrice("0"); setProviderPricingConfigured(false); setProviderMonthlyBudget("0");
    setProviderEnabled(true); setProviderPaidApproved(false); setProviderFallback(false);
  };

  const editProvider = (provider: AiProvider) => {
    setProviderId(provider.id); setProviderKind(provider.kind); setProviderName(provider.display_name);
    setProviderEndpoint(provider.endpoint ?? ""); setProviderModel(provider.models[0]?.id ?? "");
    setProviderApiKey(""); setProviderCapabilities(provider.models[0]?.capabilities ?? ["text"]);
    setProviderPriority(String(provider.priority));
    setProviderInputPrice(String((provider.models[0]?.input_price_micros_per_million ?? 0) / 1_000_000));
    setProviderOutputPrice(String((provider.models[0]?.output_price_micros_per_million ?? 0) / 1_000_000));
    setProviderPricingConfigured(provider.models[0]?.pricing_configured ?? false);
    setProviderMonthlyBudget(provider.monthly_budget_micros == null ? "" : String(provider.monthly_budget_micros / 1_000_000));
    setProviderEnabled(provider.enabled); setProviderPaidApproved(provider.paid_requests_approved);
    setProviderFallback(provider.allow_fallback);
  };

  const saveProvider = async () => {
    const modelId = providerModel.trim();
    if (!providerId.trim() || !providerName.trim() || !modelId) {
      setProviderMessage("Provider ID, display name, and model ID are required."); return;
    }
    if (providerKind === "open_ai_compatible" && !providerEndpoint.trim()) {
      setProviderMessage("Enter an HTTPS endpoint for this OpenAI-compatible provider."); return;
    }
    const numberOrZero = (value: string) => Number.isFinite(Number(value)) && Number(value) >= 0 ? Number(value) : 0;
    const existing = aiProviders.find((item) => item.id === providerId.trim());
    const provider: AiProvider = {
      id: providerId.trim(), kind: providerKind, display_name: providerName.trim(),
      endpoint: providerKind === "open_ai_compatible" ? providerEndpoint.trim() : null,
      enabled: providerEnabled, priority: Math.max(0, Math.min(255, Math.round(numberOrZero(providerPriority)))),
      allow_fallback: providerFallback, paid_requests_approved: providerPaidApproved,
      monthly_budget_micros: providerMonthlyBudget.trim() === "" ? null : Math.round(numberOrZero(providerMonthlyBudget) * 1_000_000),
      monthly_spend_micros: existing?.monthly_spend_micros ?? 0,
      credential_configured: existing?.credential_configured ?? false,
      models: [{
        id: modelId, enabled: true, capabilities: providerCapabilities,
        input_price_micros_per_million: Math.round(numberOrZero(providerInputPrice) * 1_000_000),
        output_price_micros_per_million: Math.round(numberOrZero(providerOutputPrice) * 1_000_000),
        pricing_configured: providerPricingConfigured,
      }],
    };
    setProviderBusy(true); setProviderMessage("");
    try {
      const providers = await invoke<AiProvider[]>("save_ai_provider", { provider, apiKey: providerApiKey.trim() || null });
      setAiProviders(providers); setProviderApiKey("");
      setProviderMessage("Provider settings saved. The API key, if supplied, is stored in the operating-system credential store.");
    } catch (error) { setProviderMessage(String(error)); }
    finally { setProviderBusy(false); }
  };

  const runAiTask = async () => {
    const userPrompt = prompt.trim();
    if (!userPrompt || aiBusy) return;
    setAiBusy(true);
    setAiResponse(null);
    setAiPreview(null);
    setAiPlanError("");
    setProviderMessage("");
    try {
      const context = {
        composition: { width: document.composition.width, height: document.composition.height, fps: document.composition.fps, duration_seconds: document.composition.duration_seconds },
        layers: document.composition.layers.map((layer) => ({
          id: layer.id, kind: layer.kind, name: layer.name, text: layer.text,
          start_seconds: layer.start_seconds, end_seconds: layer.end_seconds,
          transform: layer.transform ?? {}, animation: layer.animation ?? {},
          font_size: layer.font_size, width: layer.width, height: layer.height,
          fill: layer.fill, shape: layer.shape, blend_mode: layer.blend_mode ?? "normal",
          mask: layer.mask ?? null, track_matte: layer.track_matte ?? null,
          effects: { blur_radius: layer.blur_radius ?? 0, glow_radius: layer.glow_radius ?? 0 },
        })),
        selected_layer_id: selectedProjectLayer?.id ?? null,
        media_assets: mediaAssets.slice(0, 100).map((asset) => ({
          name: asset.name, kind: asset.kind, size_bytes: asset.size_bytes,
          pixel_width: asset.pixel_width, pixel_height: asset.pixel_height, duration_seconds: asset.duration_seconds,
        })),
        render_state: renderJobs.map((job) => ({
          status: job.status, stage: job.stage, progress: job.progress,
        })).slice(0, 25),
      };
      const fullPrompt = "You are the AI Director for Motion Engine. Return ONLY one valid JSON object, no markdown fences and no extra prose. Create a concise editable plan. Never claim edits have already been applied. Use only these operations:\n" +
        '- add_text: {op:"add_text",id,text,font_size,fill,start_seconds,end_seconds,x,y}; optional font_family.\n' +
        '- add_shape: {op:"add_shape",id,shape:"rectangle"|"ellipse",width,height,fill,start_seconds,end_seconds,x,y}.\n' +
        '- set_text: {op:"set_text",layer_id,text}.\n' +
        '- set_timing: {op:"set_timing",layer_id,start_seconds,end_seconds}; start >= 0, end > start, end <= composition duration.\n' +
        '- set_mask: {op:"set_mask",layer_id,shape:"rectangle"|"ellipse",x,y,width,height,inverted,feather}; text/shape only; feather 0..256.\n' +
        '- clear_mask: {op:"clear_mask",layer_id}.\n' +
        '- set_track_matte: {op:"set_track_matte",layer_id,source_layer_id,mode:"alpha"|"alpha_inverted"|"luma"|"luma_inverted"}; source must be another existing layer.\n' +
        '- clear_track_matte: {op:"clear_track_matte",layer_id}.\n' +
        '- set_blend_mode: {op:"set_blend_mode",layer_id,mode:"normal"|"multiply"|"screen"|"add"|"overlay"}; visual layers only.\n' +
        '- set_fill: {op:"set_fill",layer_id,fill}; text/shape layer only.\n' +
        '- set_gradient: {op:"set_gradient",layer_id,start_color,end_color,angle_degrees}; shape layers only; use hex colors.\n' +
        '- clear_gradient: {op:"clear_gradient",layer_id}; shape layers only.\n' +
        '- set_drop_shadow: {op:"set_drop_shadow",layer_id,color,offset_x,offset_y,blur_radius}; text/shape layers only; blur 0..256.\n' +
        '- clear_drop_shadow: {op:"clear_drop_shadow",layer_id}; text/shape layers only.\n' +
        '- set_effect: {op:"set_effect",layer_id,effect,value}; effect is blur_radius or glow_radius, value 0..64.\n' +
        '- set_transform: {op:"set_transform",layer_id,property,value}; property: x,y,scale_x,scale_y,rotation_degrees,opacity.\n' +
        '- add_keyframe: {op:"add_keyframe",layer_id,property,time_seconds,value,easing}; easing: linear,ease_in,ease_out,ease_in_out.\n' +
        'Return exactly: {"version":1,"summary":"short explanation","operations":[...]}. Use unique IDs, existing layer IDs for edits, hex colors, composition pixel coordinates, valid timeline times, and at most 20 operations.\n\n' +
        "Current project context:\n" + JSON.stringify(context) + "\n\nUser request:\n" + userPrompt;
      const request: AiRouteRequest = {
        task: "structured_project_edit",
        input_tokens: Math.max(1, fullPrompt.length),
        expected_output_tokens: 2048,
      };
      const result = await invoke<AiTextTaskResult>("execute_ai_text_task", { request, prompt: fullPrompt });
      setAiResponse(result);
      try {
        const preview = await invoke<AiEditPreview>("preview_ai_edit_plan", { projectJson, planJson: result.text });
        setAiPreview(preview);
        setAiPreviewImage(null);
      } catch (error) {
        setAiPlanError(String(error));
      }
      setAiProviders(await invoke<AiProvider[]>("list_ai_providers"));
    } catch (error) {
      setProviderMessage("AI request failed: " + String(error));
    } finally {
      setAiBusy(false);
    }
  };

  const renderAiPlanPreview = async () => {
    if (!aiPreview || aiPreviewBusy) return;
    setAiPreviewBusy(true);
    setAiPreviewImage(null);
    try {
      const proposedProject = JSON.parse(aiPreview.project_json) as typeof initialProject;
      const composition = proposedProject.composition;
      const frameRate = Number(composition.fps) || 30;
      const time = Math.min(Math.max(0, previewTime), Math.max(0, Number(composition.duration_seconds) - 0.001));
      const fontPath = await open({
        title: "Choose a font for AI plan preview",
        multiple: false,
        filters: [{ name: "Font", extensions: ["ttf", "otf"] }],
      });
      if (!fontPath || Array.isArray(fontPath)) return;
      const hasActiveVideo = composition.layers.some((layer) =>
        layer.kind === "video" && time >= Number(layer.start_seconds ?? 0) && time < Number(layer.end_seconds ?? composition.duration_seconds)
      );
      let ffmpegPath: string | null = null;
      if (hasActiveVideo) {
        const selectedFfmpeg = await open({
          title: "Choose FFmpeg to decode AI preview video",
          multiple: false,
          filters: [{ name: "FFmpeg", extensions: ["exe"] }],
        });
        if (!selectedFfmpeg || Array.isArray(selectedFfmpeg)) return;
        ffmpegPath = selectedFfmpeg;
      }
      const image = await invoke<string>("render_preview_frame", {
        projectJson: aiPreview.project_json,
        fontPath,
        timeSeconds: Math.min(Math.round(time * frameRate) / frameRate, Math.max(0, Number(composition.duration_seconds) - 0.001)),
        projectPath: projectPath ?? "",
        ffmpegPath,
      });
      setAiPreviewImage(image);
    } catch (error) {
      setAiPlanError("Could not render visual preview: " + String(error));
    } finally {
      setAiPreviewBusy(false);
    }
  };

  const applyAiPlan = () => {
    if (!aiPreview) return;
    const next = JSON.parse(aiPreview.project_json) as typeof initialProject;
    commitProject(aiPreview.project_json);
    const nextLayers: Layer[] = next.composition.layers.map((layer, index) => ({
      id: index + 1,
      name: layer.kind === "text" ? String(layer.text || "Text layer") : layer.kind === "image" ? String(layer.source || "Image layer") : layer.kind === "video" ? String(layer.source || "Video layer") : layer.kind === "audio" ? String(layer.source || "Audio layer") : "Shape layer",
      kind: layer.kind === "text" ? "Text" : layer.kind === "image" ? "Image" : layer.kind === "video" ? "Video" : layer.kind === "audio" ? "Audio" : "Shape",
      color: layer.kind === "text" ? "#8b7cff" : layer.kind === "image" ? "#d4a85c" : layer.kind === "video" ? "#bd7c56" : layer.kind === "audio" ? "#4da6bd" : "#4b9d8d",
    }));
    setLayers(nextLayers);
    const preferredAffectedId = [...aiPreview.affected_layer_ids].reverse().find((id) =>
      next.composition.layers.some((layer) => layer.id === id)
    );
    const affectedIndex = preferredAffectedId
      ? next.composition.layers.findIndex((layer) => layer.id === preferredAffectedId)
      : -1;
    if (affectedIndex >= 0) setSelectedLayer(affectedIndex + 1);
    else if (selectedLayer > nextLayers.length) setSelectedLayer(nextLayers.length);
    setAiPreview(null);
    setProjectMessage("AI edit plan applied. You can undo the entire change with Undo.");
  };

  const deleteProvider = async (id: string) => {
    setProviderBusy(true);
    try {
      const providers = await invoke<AiProvider[]>("remove_ai_provider", { providerId: id });
      setAiProviders(providers);
      if (providerId === id) resetProviderForm();
      setProviderMessage("Provider and its saved credential were removed.");
    } catch (error) { setProviderMessage(String(error)); }
    finally { setProviderBusy(false); }
  };

  const commitProject = (next: string) => {
    setUndoStack((stack) => [...stack.slice(-49), projectJson]);
    setRedoStack([]);
    setProjectJson(next);
    frameCache.current.clear();
    setPreviewImage(null);
  };

  const applyProjectCommand = async (command: Record<string, unknown>) => {
    try {
      const next = await invoke<string>("apply_project_command", {
        projectJson,
        commandJson: JSON.stringify(command),
      });
      commitProject(next);
      return true;
    } catch (error) {
      setProjectMessage(`Edit command failed: ${String(error)}`);
      return false;
    }
  };

  const applyProjectCommands = async (commands: Record<string, unknown>[]) => {
    try {
      const next = await invoke<string>("apply_project_commands", {
        projectJson,
        commandsJson: JSON.stringify(commands),
      });
      commitProject(next);
      return true;
    } catch (error) {
      setProjectMessage(`Edit command batch failed: ${String(error)}`);
      return false;
    }
  };

  const undoProject = () => {
    if (!undoStack.length) return;
    const previous = undoStack[undoStack.length - 1];
    setRedoStack((stack) => [...stack, projectJson]);
    setUndoStack((stack) => stack.slice(0, -1));
    setProjectJson(previous);
    setPreviewImage(null);
  };

  const redoProject = () => {
    if (!redoStack.length) return;
    const next = redoStack[redoStack.length - 1];
    setUndoStack((stack) => [...stack, projectJson]);
    setRedoStack((stack) => stack.slice(0, -1));
    setProjectJson(next);
    setPreviewImage(null);
  };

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
    } catch (error) { setProjectMessage(String(error)); }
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
      const parsed = JSON.parse(loaded) as typeof initialProject;
      setProjectJson(loaded);
      const loadedLayers: Layer[] = parsed.composition.layers.map((layer, index) => ({
        id: index + 1,
        name: layer.kind === "text" ? String(layer.text || "Text layer") : layer.kind === "image" ? String(layer.source || "Image layer") : layer.kind === "video" ? String(layer.source || "Video layer") : layer.kind === "audio" ? String(layer.source || "Audio layer") : "Shape layer",
        kind: layer.kind === "text" ? "Text" : layer.kind === "image" ? "Image" : layer.kind === "video" ? "Video" : layer.kind === "audio" ? "Audio" : "Shape",
        color: layer.kind === "text" ? "#8b7cff" : layer.kind === "image" ? "#d4a85c" : layer.kind === "video" ? "#bd7c56" : layer.kind === "audio" ? "#4da6bd" : "#4b9d8d",
      }));
      setLayers(loadedLayers);
      setSelectedLayer(loadedLayers[0]?.id ?? 0);
      setUndoStack([]);
      setRedoStack([]);
      setPreviewImage(null);
      setPreviewTime(0);
      setProjectPath(selected);
      const assets = await invoke<MediaAsset[]>("list_project_media", { projectPath: selected });
      setMediaAssets(assets);
      setProjectMessage(`Opened ${parsed.name ?? "project"} · ${assets.length} media assets`);
    } catch (error) { setProjectMessage(String(error)); }
  };

  const importMedia = async () => {
    if (!projectPath) {
      setProjectMessage("Save this project first, then import media. Assets are copied beside the project.");
      return;
    }
    try {
      const selected = await open({
        title: "Import project media",
        multiple: true,
        filters: [{ name: "Supported media", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "mp4", "mov", "mkv", "webm", "avi", "m4v", "mp3", "wav", "flac", "aac", "ogg", "m4a", "ttf", "otf", "woff", "woff2"] }],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      const assets = await invoke<MediaAsset[]>("import_project_media", { filePaths: paths, projectPath });
      setMediaAssets(assets);
      setProjectMessage(`Imported ${paths.length} media file(s) into the project library`);
    } catch (error) { setProjectMessage(String(error)); }
  };

  const removeMedia = async (asset: MediaAsset) => {
    if (!projectPath) return;
    try {
      const assets = await invoke<MediaAsset[]>("delete_project_media", { assetId: asset.id, projectPath, projectJson });
      setMediaAssets(assets);
      setProjectMessage(`Removed ${asset.name} from this project`);
    } catch (error) { setProjectMessage(String(error)); }
  };

  const formatBytes = (bytes: number) => {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  };

  const renderPreview = async () => {
    try {
      const fontPath = await open({
        title: "Choose a font for preview",
        multiple: false,
        filters: [{ name: "Font", extensions: ["ttf", "otf"] }],
      });
      if (!fontPath || Array.isArray(fontPath)) return;
      const hasActiveVideo = document.composition.layers.some((layer) =>
        layer.kind === "video" && previewTime >= Number(layer.start_seconds ?? 0) && previewTime < Number(layer.end_seconds ?? duration)
      );
      let ffmpegPath: string | null = null;
      if (hasActiveVideo) {
        const selectedFfmpeg = await open({ title: "Choose FFmpeg to decode video preview", multiple: false, filters: [{ name: "FFmpeg", extensions: ["exe"] }] });
        if (!selectedFfmpeg || Array.isArray(selectedFfmpeg)) return;
        ffmpegPath = selectedFfmpeg;
      }
      const image = await renderFrameAt(previewTime, fontPath, ffmpegPath);
      setPreviewImage(image);
      setProjectMessage("Preview rendered");
    } catch (error) { setProjectMessage(String(error)); }
  };

  const renderFrameAt = async (timeSeconds: number, fontPath: string, ffmpegPath: string | null) => {
    const frameRate = Number(document.composition.fps) || 30;
    const frameIndex = Math.max(0, Math.round(timeSeconds * frameRate));
    const cacheKey = `${projectJson}::${fontPath}::${ffmpegPath ?? ""}::${frameIndex}`;
    const cached = frameCache.current.get(cacheKey);
    if (cached) return cached;
    const pending = frameRequests.current.get(cacheKey);
    if (pending) return pending;
    const request = invoke<string>("render_preview_frame", {
      projectJson, fontPath,
      timeSeconds: Math.min(frameIndex / frameRate, Math.max(0, duration - 0.001)),
      projectPath: projectPath ?? "", ffmpegPath,
    }).then((image) => {
      frameCache.current.set(cacheKey, image);
      while (frameCache.current.size > 24) {
        const oldest = frameCache.current.keys().next().value;
        if (oldest === undefined) break;
        frameCache.current.delete(oldest);
      }
      return image;
    }).finally(() => {
      frameRequests.current.delete(cacheKey);
    });
    frameRequests.current.set(cacheKey, request);
    return request;
  };

  const startPlayback = async () => {
    try {
      const fontPath = await open({ title: "Choose playback font", multiple: false, filters: [{ name: "Font", extensions: ["ttf", "otf"] }] });
      if (!fontPath || Array.isArray(fontPath)) return;
      const hasVideo = document.composition.layers.some((layer) => layer.kind === "video");
      let ffmpegPath: string | null = null;
      if (hasVideo) {
        const selected = await open({ title: "Choose FFmpeg for video playback", multiple: false, filters: [{ name: "FFmpeg", extensions: ["exe"] }] });
        if (!selected || Array.isArray(selected)) return;
        ffmpegPath = selected;
      }
      setPlaybackSettings({ fontPath, ffmpegPath });
      setPlaybackStatus("Rendering frames…");
      setPlaying(true);
    } catch (error) { setProjectMessage(String(error)); }
  };

  const exportVideo = async () => {
    try {
      if (!projectPath) { setProjectMessage("Save the project before adding a render job."); return; }
      const fontPath = await open({ title: "Choose export font", multiple: false, filters: [{ name: "Font", extensions: ["ttf", "otf"] }] });
      if (!fontPath || Array.isArray(fontPath)) return;
      const ffmpegPath = await open({ title: "Choose FFmpeg executable", multiple: false, filters: [{ name: "FFmpeg", extensions: ["exe"] }] });
      if (!ffmpegPath || Array.isArray(ffmpegPath)) return;
      const outputPath = await save({ title: "Add MP4 to render queue", defaultPath: `${document.name || "Motion-Engine"}.mp4`, filters: [{ name: "MP4 video", extensions: ["mp4"] }] });
      if (!outputPath) return;
      const jobId = await invoke<string>("start_render_job", {
        projectJson, fontPath, outputPath, ffmpegPath, projectPath,
        overwrite: true, quality: exportQuality,
      });
      setRenderJobs(await invoke<RenderJob[]>("list_render_jobs"));
      setProjectMessage(`Added to render queue: ${jobId}`);
    } catch (error) { setProjectMessage(String(error)); }
  };

  const addLayer = (kind: "Text" | "Shape") => {
    const id = Math.max(0, ...layers.map((layer) => layer.id)) + 1;
    const layerId = `${kind.toLowerCase()}-${Date.now()}-${id}`;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const common = {
      id: layerId,
      start_seconds: 0,
      end_seconds: next.composition.duration_seconds,
      transform: {
        x: next.composition.width / 2, y: next.composition.height / 2,
        scale_x: 1, scale_y: 1, rotation_degrees: 0, opacity: 1,
      },
      animation: {},
      blend_mode: "normal",
      blur_radius: 0,
      glow_radius: 0,
    };
    const projectLayer: ProjectLayer = kind === "Text"
      ? { kind: "text", ...common, text: "New text", font_family: "Arial", font_size: 72, fill: { r: 1, g: 1, b: 1, a: 1 } }
      : { kind: "shape", ...common, shape: "rectangle", width: 320, height: 180, fill: { r: 0.45, g: 0.35, b: 0.95, a: 1 } };
    next.composition.layers.unshift(projectLayer);
    commitProject(JSON.stringify(next));
    setLayers((current) => [{
      id, name: kind === "Text" ? "New text" : "New rectangle", kind,
      color: kind === "Text" ? "#8b7cff" : "#4b9d8d",
    }, ...current]);
    setSelectedLayer(id);
  };

  const addImageLayer = (asset: MediaAsset) => {
    if (asset.kind !== "image") return;
    if (!projectPath) {
      setProjectMessage("Save the project before adding image layers.");
      return;
    }
    const id = Math.max(0, ...layers.map((layer) => layer.id)) + 1;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const sourceWidth = asset.pixel_width ?? next.composition.width;
    const sourceHeight = asset.pixel_height ?? next.composition.height;
    const fitScale = Math.min((next.composition.width * 0.8) / sourceWidth, (next.composition.height * 0.8) / sourceHeight);
    const imageLayer: ProjectLayer = {
      kind: "image",
      id: `image-${Date.now()}-${id}`,
      source: asset.relative_path,
      width: Math.max(1, sourceWidth * fitScale),
      height: Math.max(1, sourceHeight * fitScale),
      start_seconds: 0,
      end_seconds: next.composition.duration_seconds,
      transform: {
        x: next.composition.width / 2, y: next.composition.height / 2,
        scale_x: 1, scale_y: 1, rotation_degrees: 0, opacity: 1,
      },
      animation: {},
      blend_mode: "normal",
    };
    next.composition.layers.unshift(imageLayer);
    commitProject(JSON.stringify(next));
    setLayers((current) => [{ id, name: asset.name, kind: "Image", color: "#d4a85c" }, ...current]);
    setSelectedLayer(id);
    setProjectMessage(`Added ${asset.name} to the timeline`);
  };

  const addVideoLayer = (asset: MediaAsset) => {
    if (asset.kind !== "video") return;
    if (!projectPath) {
      setProjectMessage("Save the project before adding video layers.");
      return;
    }
    const id = Math.max(0, ...layers.map((layer) => layer.id)) + 1;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const sourceWidth = asset.pixel_width ?? next.composition.width;
    const sourceHeight = asset.pixel_height ?? next.composition.height;
    const fitScale = Math.min((next.composition.width * 0.8) / sourceWidth, (next.composition.height * 0.8) / sourceHeight);
    const defaultClipDuration = asset.duration_seconds && Number.isFinite(asset.duration_seconds)
      ? asset.duration_seconds : 5;
    const videoLayer: ProjectLayer = {
      kind: "video",
      id: `video-${Date.now()}-${id}`,
      source: asset.relative_path,
      width: Math.max(1, sourceWidth * fitScale),
      height: Math.max(1, sourceHeight * fitScale),
      start_seconds: 0,
      end_seconds: Math.min(defaultClipDuration, next.composition.duration_seconds),
      source_in_seconds: 0,
      playback_rate: 1,
      transform: {
        x: next.composition.width / 2, y: next.composition.height / 2,
        scale_x: 1, scale_y: 1, rotation_degrees: 0, opacity: 1,
      },
      animation: {},
      blend_mode: "normal",
    };
    next.composition.layers.unshift(videoLayer);
    commitProject(JSON.stringify(next));
    setLayers((current) => [{ id, name: asset.name, kind: "Video", color: "#bd7c56" }, ...current]);
    setSelectedLayer(id);
    setProjectMessage(`Added ${asset.name} as a video layer · adjust its End time in the Inspector`);
  };

  const updateComposition = (field: "width" | "height" | "fps" | "duration_seconds", value: number) => {
    if (!Number.isFinite(value)) return;
    const next = JSON.parse(projectJson) as typeof initialProject;
    if (field === "width" || field === "height") {
      next.composition[field] = Math.round(Math.min(8192, Math.max(16, value)));
    } else if (field === "fps") {
      next.composition.fps = Math.min(240, Math.max(1, value));
    } else {
      next.composition.duration_seconds = Math.min(3600, Math.max(0.1, value));
      const newDuration = next.composition.duration_seconds;
      for (const layer of next.composition.layers) {
        const previousStart = Number(layer.start_seconds ?? 0);
        const previousEnd = Number(layer.end_seconds ?? newDuration);
        layer.start_seconds = Math.max(0, Math.min(previousStart, newDuration - 0.01));
        layer.end_seconds = Math.min(newDuration, Math.max(layer.start_seconds + 0.01, previousEnd));
        if (layer.kind === "audio") {
          const clipDuration = layer.end_seconds - layer.start_seconds;
          layer.fade_in_seconds = Math.min(Number(layer.fade_in_seconds ?? 0), clipDuration);
          layer.fade_out_seconds = Math.min(Number(layer.fade_out_seconds ?? 0), clipDuration);
        }
        for (const track of Object.values(layer.animation ?? {}) as Array<{ keyframes?: Array<{ time_seconds: number }> }>) {
          if (track.keyframes) track.keyframes = track.keyframes.filter((frame) => frame.time_seconds <= newDuration);
        }
        if (Array.isArray(layer.motion_path?.segments)) {
          layer.motion_path.segments = layer.motion_path.segments.filter((segment: { end_seconds: number }) => segment.end_seconds <= newDuration);
          if (!layer.motion_path.segments.length) delete layer.motion_path;
        }
      }
    }
    commitProject(JSON.stringify(next));
    if (field === "duration_seconds") setPreviewTime((time) => Math.min(time, next.composition.duration_seconds));
    setProjectMessage("Composition settings updated");
  };

  const updateSelectedVideoTiming = (field: "source_in_seconds" | "playback_rate", value: number) => {
    if (!Number.isFinite(value) || selectedIndex < 0 || selectedProjectLayer?.kind !== "video") return;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const layer = next.composition.layers[selectedIndex];
    layer[field] = field === "source_in_seconds" ? Math.max(0, value) : Math.min(8, Math.max(0.05, value));
    commitProject(JSON.stringify(next));
    setProjectMessage(field === "source_in_seconds" ? "Video source offset updated" : "Video playback rate updated");
  };

  const updateSelectedAudioSettings = (field: "source_in_seconds" | "volume" | "playback_rate" | "fade_in_seconds" | "fade_out_seconds", value: number) => {
    if (!Number.isFinite(value) || selectedIndex < 0 || selectedProjectLayer?.kind !== "audio") return;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const layer = next.composition.layers[selectedIndex];
    const clipDuration = Number(layer.end_seconds) - Number(layer.start_seconds);
    const limits: Record<string, number[]> = {
      source_in_seconds: [0, 1_000_000], volume: [0, 4], playback_rate: [0.05, 8],
      fade_in_seconds: [0, clipDuration], fade_out_seconds: [0, clipDuration],
    };
    layer[field] = Math.min(limits[field][1], Math.max(limits[field][0], value));
    commitProject(JSON.stringify(next));
    setProjectMessage("Audio clip settings updated");
  };

  const addAudioLayer = (asset: MediaAsset) => {
    if (asset.kind !== "audio") return;
    if (!projectPath) {
      setProjectMessage("Save the project before adding audio clips.");
      return;
    }
    const id = Math.max(0, ...layers.map((layer) => layer.id)) + 1;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const audioLayer: ProjectLayer = {
      kind: "audio",
      id: `audio-${Date.now()}-${id}`,
      source: asset.relative_path,
      start_seconds: 0,
      end_seconds: next.composition.duration_seconds,
      source_in_seconds: 0,
      volume: 1,
      playback_rate: 1,
      fade_in_seconds: 0,
      fade_out_seconds: 0,
    };
    next.composition.layers.unshift(audioLayer);
    commitProject(JSON.stringify(next));
    setLayers((current) => [{ id, name: asset.name, kind: "Audio", color: "#4da6bd" }, ...current]);
    setSelectedLayer(id);
    setAudioWaveform([]);
    setProjectMessage(`Added ${asset.name} as an audio clip`);
  };

  const loadAudioWaveform = async () => {
    if (!projectPath || selectedProjectLayer?.kind !== "audio") return;
    const asset = mediaAssets.find((item) => item.relative_path === selectedProjectLayer.source);
    if (!asset) {
      setProjectMessage("Audio asset is missing from this project's media library.");
      return;
    }
    try {
      const ffmpegPath = await open({ title: "Choose FFmpeg to analyze audio waveform", multiple: false, filters: [{ name: "FFmpeg", extensions: ["exe"] }] });
      if (!ffmpegPath || Array.isArray(ffmpegPath)) return;
      const peaks = await invoke<number[]>("audio_waveform", { assetId: asset.id, projectPath, ffmpegPath });
      setAudioWaveform(peaks);
      setAudioWaveformSource(selectedProjectLayer.source);
      setProjectMessage(`Waveform loaded · ${peaks.length} samples`);
    } catch (error) { setProjectMessage(String(error)); }
  };

  const updateSelectedTiming = (field: "start_seconds" | "end_seconds", value: number) => {
    if (!Number.isFinite(value) || selectedIndex < 0) return;
    const layer = selectedProjectLayer;
    if (!layer) return;
    const start = field === "start_seconds"
      ? Math.max(0, Math.min(layer.end_seconds - 0.01, value))
      : layer.start_seconds;
    const end = field === "end_seconds"
      ? Math.min(document.composition.duration_seconds, Math.max(layer.start_seconds + 0.01, value))
      : layer.end_seconds;
    if (layer.kind !== "audio") {
      void applyProjectCommand({
        command: "set_timing", layer_id: String(layer.id), start_seconds: start, end_seconds: end,
      }).then((applied) => { if (applied) setProjectMessage("Layer timing updated"); });
      return;
    }
    const next = JSON.parse(projectJson) as typeof initialProject;
    const audio = next.composition.layers[selectedIndex];
    audio.start_seconds = start;
    audio.end_seconds = end;
    if (audio.kind === "audio") {
      const clipDuration = end - start;
      audio.fade_in_seconds = Math.min(Number(audio.fade_in_seconds ?? 0), clipDuration);
      audio.fade_out_seconds = Math.min(Number(audio.fade_out_seconds ?? 0), clipDuration);
    }
    commitProject(JSON.stringify(next));
    setProjectMessage("Layer timing updated");
  };

  const updateSelectedTransform = (field: TransformKey, value: number) => {
    if (!Number.isFinite(value) || selectedIndex < 0 || !selectedProjectLayer?.transform) return;
    const bounded = field === "opacity" ? Math.min(1, Math.max(0, value)) : value;
    void applyProjectCommand({
      command: "set_transform", layer_id: String(selectedProjectLayer.id), property: field, value: bounded,
    });
  };

  const updateSelectedText = (value: string) => {
    if (selectedIndex < 0 || selectedProjectLayer?.kind !== "text") return;
    void applyProjectCommand({ command: "set_text", layer_id: String(selectedProjectLayer.id), text: value })
      .then((applied) => {
        if (applied) setLayers((current) => current.map((layer) => layer.id === selectedLayer ? { ...layer, name: value || "Text layer" } : layer));
      });
  };

  const updateSelectedDimension = (field: "width" | "height" | "font_size", value: number) => {
    if (!Number.isFinite(value) || value <= 0 || selectedIndex < 0 || !selectedProjectLayer) return;
    if (field === "font_size") {
      if (selectedProjectLayer.kind !== "text") return;
      void applyProjectCommand({
        command: "set_text_font_size", layer_id: String(selectedProjectLayer.id), font_size: value,
      });
      return;
    }
    if (selectedProjectLayer.kind !== "shape") return;
    const width = field === "width" ? value : Number(selectedProjectLayer.width);
    const height = field === "height" ? value : Number(selectedProjectLayer.height);
    void applyProjectCommand({
      command: "set_shape_dimensions", layer_id: String(selectedProjectLayer.id), width, height,
    });
  };

  const updateSelectedColor = (hex: string) => {
    if (selectedIndex < 0 || !/^#[0-9a-fA-F]{6}$/.test(hex) || !selectedProjectLayer) return;
    const previous = selectedProjectLayer.fill ?? { a: 1 };
    const color = {
      r: parseInt(hex.slice(1, 3), 16) / 255,
      g: parseInt(hex.slice(3, 5), 16) / 255,
      b: parseInt(hex.slice(5, 7), 16) / 255,
      a: Number(previous.a ?? 1),
    };
    void applyProjectCommand({
      command: "set_fill", layer_id: String(selectedProjectLayer.id), color,
    });
  };

  const updateSelectedEffect = (field: "blur_radius" | "glow_radius", value: number) => {
    if (!Number.isFinite(value) || selectedIndex < 0 || !selectedProjectLayer) return;
    void applyProjectCommand({
      command: "set_effect", layer_id: String(selectedProjectLayer.id),
      effect: field, value: Math.min(64, Math.max(0, value)),
    });
  };

  const addTransformKeyframes = () => {
    if (selectedIndex < 0 || !selectedProjectLayer || selectedProjectLayer.kind === "audio" || !selectedProjectLayer.transform) return;
    const layerId = String(selectedProjectLayer.id);
    const commands = (["x", "y", "scale_x", "scale_y", "rotation_degrees", "opacity"] as TransformKey[])
      .map((property) => ({
        command: "upsert_keyframe",
        layer_id: layerId,
        property,
        keyframe: {
          time_seconds: previewTime,
          value: Number(selectedProjectLayer.transform?.[property] ?? 0),
          easing: "linear",
        },
      }));
    void applyProjectCommands(commands).then((applied) => {
      if (applied) setProjectMessage("Transform keyframes added");
    });
  };

  const updateKeyframeValue = (property: TransformKey, time: number, value: number) => {
    if (selectedIndex < 0 || !Number.isFinite(value)) return;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const layer = next.composition.layers[selectedIndex];
    const animation = (layer.animation ?? {}) as Record<string, { keyframes?: Array<{ time_seconds: number; value: number; easing?: string }> }>;
    const frames = animation[property]?.keyframes ?? [];
    const frame = frames.find((item) => Math.abs(item.time_seconds - time) < 1e-6);
    if (!frame) return;
    frame.value = property === "opacity" ? Math.min(1, Math.max(0, value)) : value;
    animation[property] = { keyframes: frames };
    layer.animation = animation;
    commitProject(JSON.stringify(next));
    setProjectMessage("Keyframe value updated");
  };

  const updateKeyframeTime = (property: TransformKey, oldTime: number, newTime: number) => {
    if (selectedIndex < 0 || !Number.isFinite(newTime)) return;
    const boundedTime = Math.min(duration, Math.max(0, newTime));
    const next = JSON.parse(projectJson) as typeof initialProject;
    const layer = next.composition.layers[selectedIndex];
    const animation = (layer.animation ?? {}) as Record<string, { keyframes?: Array<{ time_seconds: number; value: number; easing?: string }> }>;
    const frames = animation[property]?.keyframes ?? [];
    const frame = frames.find((item) => Math.abs(item.time_seconds - oldTime) < 1e-6);
    if (!frame) return;
    if (frames.some((item) => item !== frame && Math.abs(item.time_seconds - boundedTime) < 1e-6)) {
      setProjectMessage("A keyframe already exists at that time");
      return;
    }
    frame.time_seconds = boundedTime;
    frames.sort((left, right) => left.time_seconds - right.time_seconds);
    animation[property] = { keyframes: frames };
    layer.animation = animation;
    commitProject(JSON.stringify(next));
    setProjectMessage("Keyframe timing updated");
  };

  const updateKeyframeEasing = (property: TransformKey, time: number, easing: string) => {
    if (selectedIndex < 0 || !["linear", "ease_in", "ease_out", "ease_in_out"].includes(easing)) return;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const layer = next.composition.layers[selectedIndex];
    const animation = (layer.animation ?? {}) as Record<string, { keyframes?: Array<{ time_seconds: number; value: number; easing?: string }> }>;
    const frames = animation[property]?.keyframes ?? [];
    const frame = frames.find((item) => Math.abs(item.time_seconds - time) < 1e-6);
    if (!frame) return;
    frame.easing = easing;
    animation[property] = { keyframes: frames };
    layer.animation = animation;
    commitProject(JSON.stringify(next));
    setProjectMessage("Keyframe easing updated");
  };

  const deleteKeyframe = (property: TransformKey, time: number) => {
    if (selectedIndex < 0) return;
    const next = JSON.parse(projectJson) as typeof initialProject;
    const layer = next.composition.layers[selectedIndex];
    const animation = (layer.animation ?? {}) as Record<string, { keyframes?: Array<{ time_seconds: number; value: number; easing?: string }> }>;
    const frames = animation[property]?.keyframes ?? [];
    animation[property] = { keyframes: frames.filter((item) => Math.abs(item.time_seconds - time) >= 1e-6) };
    layer.animation = animation;
    commitProject(JSON.stringify(next));
    setProjectMessage("Keyframe deleted");
  };

  const deleteSelectedLayer = () => {
    if (selectedIndex < 0 || !selectedProjectLayer) return;
    const deletedId = selectedLayer;
    void applyProjectCommand({ command: "delete_layer", layer_id: String(selectedProjectLayer.id) })
      .then((applied) => {
        if (!applied) return;
        const remaining = layers.filter((layer) => layer.id !== deletedId);
        setLayers(remaining);
        setSelectedLayer(remaining[0]?.id ?? 0);
      });
  };

  useEffect(() => {
    let active = true;
    invoke<EngineStatus>("engine_status")
      .then((status) => { if (active) setEngineStatus(status); })
      .catch(() => { if (active) setBridgeError(true); });
    return () => { active = false; };
  }, []);

  useEffect(() => {
    if (!playing || !playbackSettings) return;
    const runId = ++playbackRun.current;
    let cancelled = false;
    let timer: number | undefined;
    let nextFrame = Math.max(0, Math.round(previewTime * document.composition.fps));
    const fps = Math.max(1, Number(document.composition.fps) || 30);
    const totalFrames = Math.max(1, Math.ceil(duration * fps));
    const renderNext = async () => {
      if (cancelled || runId !== playbackRun.current) return;
      if (nextFrame >= totalFrames) {
        setPlaying(false);
        setPlaybackStatus("Reached end");
        return;
      }
      const frameTime = nextFrame / fps;
      try {
        const hasVideo = document.composition.layers.some((layer) => layer.kind === "video"
          && frameTime >= Number(layer.start_seconds ?? 0)
          && frameTime < Number(layer.end_seconds ?? duration));
        if (hasVideo && playbackSettings.ffmpegPath && nextFrame % 3 === 0) {
          setPlaybackStatus(`Preparing video frames · ${nextFrame + 1}/${totalFrames}`);
          await invoke<number>("prefetch_preview_video_frames", {
            projectJson, startFrame: nextFrame, frameCount: 3,
            projectPath: projectPath ?? "", ffmpegPath: playbackSettings.ffmpegPath,
          });
        }
        const image = await renderFrameAt(frameTime, playbackSettings.fontPath, playbackSettings.ffmpegPath);
        if (cancelled || runId !== playbackRun.current) return;
        setPreviewImage(image);
        setPreviewTime(frameTime);
        nextFrame += 1;
        setPlaybackStatus(`Previewing · frame ${nextFrame}/${totalFrames}`);
        // Render-bound playback: advance only when the next frame is ready.
        timer = window.setTimeout(renderNext, 0);
      } catch (error) {
        if (!cancelled) {
          setPlaying(false);
          setPlaybackStatus("Playback stopped");
          setProjectMessage(`Playback error: ${String(error)}`);
        }
      }
    };
    void renderNext();
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
      playbackRun.current += 1;
    };
  }, [playing, playbackSettings, projectJson, projectPath, duration, document.composition.fps]);



  return (
    <main className="studio">
      <header className="topbar">
        <div className="brand"><span className="brand-mark">M</span><span>motion engine <b>STUDIO</b></span></div>
        <div className="project-name"><span className="status-dot" /> {document.name} <span className="muted">• Draft</span></div>
        <div className="top-actions">
          <button className="quiet-button" type="button" onClick={undoProject} disabled={!undoStack.length} title="Undo">↶</button>
          <button className="quiet-button" type="button" onClick={redoProject} disabled={!redoStack.length} title="Redo">↷</button>
          <button className="quiet-button" type="button" onClick={saveCurrentProject}>Save project</button>
          <button className="export-button" type="button" onClick={openProject}>Open project</button>
          <label className="quality-picker">Quality
            <select value={exportQuality} onChange={(event) => setExportQuality(event.target.value)}>
              <option value="draft">Draft · fast</option>
              <option value="standard">Standard</option>
              <option value="high">High</option>
              <option value="maximum">Maximum</option>
            </select>
          </label>
          <button className="export-button" type="button" onClick={exportVideo} disabled={!projectPath} title={!projectPath ? "Save the project first to enable persistent render queue" : "Add an MP4 export to the render queue"}>Add to Queue</button>
          <button className="icon-button" type="button" aria-label="Settings">⚙</button>
        </div>
      </header>
      {renderJobs.length > 0 && <section className="render-queue" aria-live="polite">
        <div className="render-queue-heading">
          <b>RENDER QUEUE · {renderJobs.length} JOB{renderJobs.length === 1 ? "" : "S"}</b>
          <span>{renderJobs.filter((job) => job.status === "running").length} running · {renderJobs.filter((job) => job.status === "queued").length} queued</span>
        </div>
        <div className="render-job-list">
          {renderJobs.map((job, index) => <div className="render-job" key={job.id}>
            <div className="render-job-top">
              <div className="render-job-title"><span className={`render-status-dot ${job.status}`} /><b title={job.output_path}>{job.output_path.split(/[\\/]/).pop()}</b><small>{job.status.toUpperCase()}</small></div>
              <div className="render-job-actions">
                {job.status === "queued" && <><button type="button" title="Move up" onClick={() => void moveRender(job.id, -1)}>↑</button><button type="button" title="Move down" onClick={() => void moveRender(job.id, 1)}>↓</button></>}
                {["queued", "running"].includes(job.status) && <button type="button" onClick={() => void cancelRender(job.id)}>Cancel</button>}
                {["failed", "cancelled", "interrupted"].includes(job.status) && <button type="button" title="Requeue from frame 1" onClick={() => void requeueRender(job.id)}>Requeue</button>}
                {["completed", "failed", "cancelled", "interrupted"].includes(job.status) && <button type="button" title="Remove job" onClick={() => void removeRender(job.id)}>×</button>}
              </div>
            </div>
            <div className="render-progress-track"><div className="render-progress-fill" style={{ width: `${Math.max(0, Math.min(100, job.progress * 100))}%` }} /></div>
            <div className="render-queue-detail"><span>{job.message}</span><span>{job.current}/{job.total} frames · {Math.round(job.progress * 100)}%</span></div>
          </div>)}
        </div>
      </section>}

      <div className="workspace">
        <aside className="left-panel">
          <div className="panel-tabs">
            {(["media", "effects", "text"] as Panel[]).map((panel) => (
              <button key={panel} className={activePanel === panel ? "tab active" : "tab"} onClick={() => setActivePanel(panel)} type="button">{panel}</button>
            ))}
          </div>
          {activePanel === "media" && <section className="panel-content">
            <div className="section-heading"><span>PROJECT MEDIA · {mediaAssets.length}</span><button type="button" className="small-plus" aria-label="Import media" onClick={importMedia}>+</button></div>
            {!mediaAssets.length ? <div className="empty-media"><div className="upload-icon">↑</div><b>Import your media</b><span>Images, video, audio and fonts are copied into a project asset folder.</span><button type="button" className="outline-button" onClick={importMedia}>Import files</button></div> :
              <div className="media-list">{mediaAssets.map((asset) => <div className="media-item" key={asset.id}><span className={`media-kind ${asset.kind}`}>{asset.kind === "image" ? "IMG" : asset.kind === "video" ? "VID" : asset.kind === "audio" ? "AUD" : "FNT"}</span><span className="media-meta"><b title={asset.name}>{asset.name}</b><small>{asset.kind.toUpperCase()} · {asset.pixel_width && asset.pixel_height ? `${asset.pixel_width}×${asset.pixel_height} · ` : ""}{asset.duration_seconds ? `${asset.duration_seconds.toFixed(1)}s · ` : ""}{formatBytes(asset.size_bytes)}</small></span>{asset.kind === "image" && <button type="button" className="media-add" title={`Add ${asset.name} to timeline`} onClick={() => addImageLayer(asset)}>＋</button>}{asset.kind === "video" && <button type="button" className="media-add" title={`Add ${asset.name} as video layer`} onClick={() => addVideoLayer(asset)}>＋</button>}{asset.kind === "audio" && <button type="button" className="media-add" title={`Add ${asset.name} as audio layer`} onClick={() => addAudioLayer(asset)}>＋</button>}<button type="button" className="media-remove" title={`Remove ${asset.name}`} aria-label={`Remove ${asset.name}`} onClick={() => removeMedia(asset)}>×</button></div>)}</div>}
            <button type="button" className="outline-button media-import-more" onClick={importMedia}>＋ Import more media</button>
          </section>}
          {activePanel === "effects" && <section className="panel-content"><div className="section-heading">EFFECT LIBRARY</div><p className="muted small">The native effect system is being connected.</p></section>}
          {activePanel === "text" && <section className="panel-content"><div className="section-heading">TEXT TOOLS</div><button className="wide-button" onClick={() => addLayer("Text")} type="button">＋ Add text layer</button></section>}
          <div className="left-footer"><span className="muted">LOCAL WORKSPACE</span><span className="local-indicator">● On device</span></div>
        </aside>

        <section className="center-workspace">
          <div className="viewer-toolbar">
            <span>COMPOSITION VIEWER</span>
            <div>
              <label className="muted">Time <input aria-label="Preview time in seconds" type="number" min="0" max={duration} step="0.1" value={previewTime} onChange={(event) => setPreviewTime(Math.max(0, Math.min(duration, Number(event.target.value))))} style={{ width: 58, marginLeft: 5, background: "#22252e", color: "#eee", border: "1px solid #363a46", borderRadius: 4, padding: 4 }} /></label>
              <button type="button" onClick={renderPreview} className="quiet-button">Render frame</button>
              <span className="muted">{document.composition.width} × {document.composition.height}</span>
            </div>
          </div>
          <div className="viewer-area"><div className="viewer-frame">
            {previewImage ? <img src={previewImage} alt="Rendered composition frame" style={{ width: "100%", height: "100%", objectFit: "contain" }} /> : <div className="viewer-placeholder"><div className="play-symbol">▶</div><b>Composition preview</b><span>Choose a font and render a frame to preview your composition.</span></div>}
          </div></div>
          <div className="transport">
            <div className="transport-buttons">
              <button type="button" aria-label="Go to start" onClick={() => { setPlaying(false); setPreviewTime(0); setPlaybackStatus("Stopped"); }}>|◀</button>
              <button type="button" className="play-button" aria-label={playing ? "Pause frame preview" : "Play frame preview"} title="Renders frames sequentially; speed depends on CPU and media complexity" onClick={() => playing ? setPlaying(false) : void startPlayback()}>{playing ? "Ⅱ" : "▶"}</button>
              <button type="button" aria-label="Go to end" onClick={() => { setPlaying(false); setPreviewTime(Math.max(0, duration - 1 / Math.max(1, Number(document.composition.fps)))); setPlaybackStatus("Stopped"); }}>▶|</button>
            </div>
            <span className="timecode">{previewTime.toFixed(2)}s</span><span className="muted">{document.composition.fps} FPS · {playbackStatus} · cache {frameCache.current.size}</span>
          </div>
          <section className="timeline">
            <div className="timeline-header"><div className="section-heading">TIMELINE <span className="muted">· {layers.length} layers</span></div><div className="timeline-actions"><button type="button" onClick={() => addLayer("Text")}>＋ Text</button><button type="button" onClick={() => addLayer("Shape")}>＋ Shape</button></div></div>
            <div className="timeline-ruler">{[0, .2, .4, .6, .8, 1].map((part) => <span key={part}>{(duration * part).toFixed(part === 0 ? 0 : 1)}s</span>)}</div>
            <div className="timeline-body">
              <div className="layer-list">{layers.map((layer) => <button key={layer.id} type="button" onClick={() => setSelectedLayer(layer.id)} className={selectedLayer === layer.id ? "layer-row selected" : "layer-row"}><span className="layer-color" style={{ background: layer.color }} /><span>{layer.name}</span><small>{layer.kind}</small></button>)}</div>
              <div className="track-area" onClick={(event) => { const rect = event.currentTarget.getBoundingClientRect(); setPreviewTime(Math.max(0, Math.min(duration, ((event.clientX - rect.left) / rect.width) * duration))); }} role="presentation">
                {layers.map((layer, index) => {
                  const projectLayer = document.composition.layers[index];
                  const animation = projectLayer?.animation ?? {};
                  const keyframeTimes = [...new Set(
                    Object.values(animation as Record<string, { keyframes?: Array<{ time_seconds: number }> }>)
                      .flatMap((track) => track?.keyframes ?? [])
                      .map((frame) => Number(frame.time_seconds))
                      .filter((time) => Number.isFinite(time) && time >= 0 && time <= duration)
                  )].sort((left, right) => left - right);
                  return <div className="track-row" key={layer.id}>
                    <div className={projectLayer?.kind === "audio" ? "clip audio-clip" : "clip"} style={{ left: `${duration ? (Number(projectLayer?.start_seconds ?? 0) / duration) * 100 : 0}%`, width: `${duration ? (Math.max(0, Number(projectLayer?.end_seconds ?? duration) - Number(projectLayer?.start_seconds ?? 0)) / duration) * 100 : 0}%`, background: layer.color + "33", borderColor: layer.color }}>
                      {projectLayer?.kind === "audio" && selectedLayer === layer.id && audioWaveformSource === projectLayer.source && audioWaveform.length > 0 && <div className="audio-waveform">{audioWaveform.map((peak, peakIndex) => <span key={peakIndex} style={{ height: `${Math.max(2, peak * 100)}%` }} />)}</div>}
                    </div>
                    {keyframeTimes.map((time) => <button
                      key={time}
                      type="button"
                      className="keyframe-marker"
                      style={{ left: `${duration ? (time / duration) * 100 : 0}%` }}
                      title={`Go to keyframe at ${time.toFixed(2)}s`}
                      aria-label={`Go to keyframe at ${time.toFixed(2)} seconds`}
                      onClick={(event) => { event.stopPropagation(); setPreviewTime(time); }}
                    />)}
                  </div>;
                })}
                <div className="playhead" style={{ left: `${duration ? (previewTime / duration) * 100 : 0}%` }} />
              </div>
            </div>
          </section>
        </section>

        <aside className="right-panel">
          <div className="inspector-header"><span>INSPECTOR</span><button type="button" className="icon-button" onClick={() => setAssistantOpen((open) => !open)} title="Toggle AI assistant">✦</button></div>
          <div className="inspector-content">
            <div className="section-heading">COMPOSITION</div>
            <div className="property-grid composition-grid">
              <label>Width<input type="number" min="16" max="8192" step="1" value={document.composition.width} onChange={(event) => updateComposition("width", Number(event.target.value))} /></label>
              <label>Height<input type="number" min="16" max="8192" step="1" value={document.composition.height} onChange={(event) => updateComposition("height", Number(event.target.value))} /></label>
              <label>Frame rate<input type="number" min="1" max="240" step="1" value={document.composition.fps} onChange={(event) => updateComposition("fps", Number(event.target.value))} /></label>
              <label>Duration (s)<input type="number" min="0.1" max="3600" step="0.1" value={document.composition.duration_seconds} onChange={(event) => updateComposition("duration_seconds", Number(event.target.value))} /></label>
            </div>
            {selectedProjectLayer && <>
              <div className="section-heading">LAYER</div>
              <input aria-label="Layer text" value={selectedProjectLayer.kind === "text" ? String(selectedProjectLayer.text ?? "") : (layers.find((layer) => layer.id === selectedLayer)?.name ?? "Shape layer")} onChange={(event) => updateSelectedText(event.target.value)} disabled={selectedProjectLayer.kind !== "text"} />
              <div className="layer-edit-actions"><button type="button" onClick={addTransformKeyframes} disabled={selectedProjectLayer.kind === "audio"}>＋ Add keyframes at {previewTime.toFixed(2)}s</button><button type="button" onClick={deleteSelectedLayer}>Delete layer</button></div>
              <div className="property-grid layer-timing-grid">
                <label>Start (s)<input type="number" min="0" max={selectedProjectLayer.end_seconds - 0.01} step="0.01" value={Number(selectedProjectLayer.start_seconds ?? 0)} onChange={(event) => updateSelectedTiming("start_seconds", Number(event.target.value))} /></label>
                <label>End (s)<input type="number" min={Number(selectedProjectLayer.start_seconds ?? 0) + 0.01} max={duration} step="0.01" value={Number(selectedProjectLayer.end_seconds ?? duration)} onChange={(event) => updateSelectedTiming("end_seconds", Number(event.target.value))} /></label>
              </div>
              {selectedProjectLayer.kind === "video" && <div className="property-grid layer-timing-grid">
                <label>Source in (s)<input type="number" min="0" step="0.01" value={Number(selectedProjectLayer.source_in_seconds ?? 0)} onChange={(event) => updateSelectedVideoTiming("source_in_seconds", Number(event.target.value))} /></label>
                <label>Playback rate<input type="number" min="0.05" max="8" step="0.05" value={Number(selectedProjectLayer.playback_rate ?? 1)} onChange={(event) => updateSelectedVideoTiming("playback_rate", Number(event.target.value))} /></label>
              </div>}              {selectedProjectLayer.kind === "audio" && <>
                <div className="section-heading effects-heading">AUDIO CLIP</div>
                <div className="property-grid layer-timing-grid">
                  <label>Source in (s)<input type="number" min="0" step="0.01" value={Number(selectedProjectLayer.source_in_seconds ?? 0)} onChange={(event) => updateSelectedAudioSettings("source_in_seconds", Number(event.target.value))} /></label>
                  <label>Speed<input type="number" min="0.05" max="8" step="0.05" value={Number(selectedProjectLayer.playback_rate ?? 1)} onChange={(event) => updateSelectedAudioSettings("playback_rate", Number(event.target.value))} /></label>
                  <label>Volume<input type="number" min="0" max="4" step="0.05" value={Number(selectedProjectLayer.volume ?? 1)} onChange={(event) => updateSelectedAudioSettings("volume", Number(event.target.value))} /></label>
                  <label>Fade in (s)<input type="number" min="0" max={Number(selectedProjectLayer.end_seconds) - Number(selectedProjectLayer.start_seconds)} step="0.05" value={Number(selectedProjectLayer.fade_in_seconds ?? 0)} onChange={(event) => updateSelectedAudioSettings("fade_in_seconds", Number(event.target.value))} /></label>
                  <label>Fade out (s)<input type="number" min="0" max={Number(selectedProjectLayer.end_seconds) - Number(selectedProjectLayer.start_seconds)} step="0.05" value={Number(selectedProjectLayer.fade_out_seconds ?? 0)} onChange={(event) => updateSelectedAudioSettings("fade_out_seconds", Number(event.target.value))} /></label>
                </div>
                <button type="button" className="outline-button" onClick={loadAudioWaveform}>Load audio waveform</button>
              </>}

              {selectedProjectLayer.kind !== "audio" && <div className="property-grid">{selectedProjectLayer.kind === "text" ? <label>Font size<input type="number" min="1" max="1000" value={Number(selectedProjectLayer.font_size ?? 72)} onChange={(event) => updateSelectedDimension("font_size", Number(event.target.value))} /></label> : <><label>Width<input type="number" min="1" value={Number(selectedProjectLayer.width ?? 320)} onChange={(event) => updateSelectedDimension("width", Number(event.target.value))} /></label><label>Height<input type="number" min="1" value={Number(selectedProjectLayer.height ?? 180)} onChange={(event) => updateSelectedDimension("height", Number(event.target.value))} /></label></>}{selectedProjectLayer.kind !== "image" && selectedProjectLayer.kind !== "video" && <label>Fill color<input aria-label="Layer fill color" type="color" value={`#${["r", "g", "b"].map((key) => Math.round(Math.min(1, Math.max(0, Number(selectedProjectLayer.fill?.[key] ?? 1))) * 255).toString(16).padStart(2, "0")).join("")}`} onChange={(event) => updateSelectedColor(event.target.value)} /></label>}</div>}
            </>}
            <div className="section-heading">KEYFRAMES <span className="muted">· {selectedKeyframes.length}</span></div>
            {selectedKeyframes.length ? <div className="keyframe-editor">
              {selectedKeyframes.map((frame) => <div className="keyframe-edit-row" key={`${frame.property}-${frame.time}`}>
                <span className="keyframe-time">{frame.property.replace("_", " ")}</span>
                <label className="keyframe-field">Time<input aria-label={`Keyframe time for ${frame.property}`} type="number" min="0" max={duration} step="0.01" value={frame.time} onChange={(event) => updateKeyframeTime(frame.property, frame.time, Number(event.target.value))} /></label>
                <label className="keyframe-field">Value<input aria-label={`Keyframe value for ${frame.property}`} type="number" step={frame.property === "scale_x" || frame.property === "scale_y" || frame.property === "opacity" ? "0.01" : "0.1"} min={frame.property === "opacity" ? 0 : undefined} max={frame.property === "opacity" ? 1 : undefined} value={frame.value} onChange={(event) => updateKeyframeValue(frame.property, frame.time, Number(event.target.value))} /></label>
                <select aria-label={`Easing for ${frame.property} at ${frame.time.toFixed(2)} seconds`} value={frame.easing} onChange={(event) => updateKeyframeEasing(frame.property, frame.time, event.target.value)}>
                  <option value="linear">Linear</option><option value="ease_in">Ease in</option><option value="ease_out">Ease out</option><option value="ease_in_out">Ease in/out</option>
                </select>
                <button type="button" className="keyframe-delete" onClick={() => deleteKeyframe(frame.property, frame.time)} aria-label={`Delete ${frame.property} keyframe at ${frame.time.toFixed(2)} seconds`}>×</button>
              </div>)}
            </div> : <p className="muted small">Select a layer and add transform keyframes to edit their timing and easing.</p>}
            {selectedProjectLayer?.kind !== "audio" && <div className="section-heading">TRANSFORM</div> }
            {selectedProjectLayer?.kind !== "audio" && <div className="property-grid">
              {([["Position X", "x", 0.1], ["Position Y", "y", 0.1], ["Scale X", "scale_x", 0.01], ["Scale Y", "scale_y", 0.01], ["Rotation", "rotation_degrees", 1], ["Opacity", "opacity", 0.01]] as Array<[string, TransformKey, number]>).map(([label, field, step]) => (
                <label key={field}>{label}<input type="number" step={step} min={field === "opacity" ? 0 : undefined} max={field === "opacity" ? 1 : undefined} value={Number(selectedTransform[field] ?? (field === "x" ? 960 : field === "y" ? 540 : field.startsWith("scale") || field === "opacity" ? 1 : 0))} onChange={(event) => updateSelectedTransform(field, Number(event.target.value))} disabled={!selectedProjectLayer || selectedProjectLayer.kind === "audio"} /></label>
              ))}
            </div>}
            <p className="muted small">{selectedProjectLayer ? "Changes apply to the selected layer." : "Select a layer to edit its properties."}</p>
            {(selectedProjectLayer?.kind === "text" || selectedProjectLayer?.kind === "shape") && <><div className="section-heading effects-heading">LAYER EFFECTS</div><div className="property-grid"><label>Gaussian blur<input type="number" min="0" max="64" step="0.5" value={Number(selectedProjectLayer.blur_radius ?? 0)} onChange={(event) => updateSelectedEffect("blur_radius", Number(event.target.value))} /></label><label>Outer glow<input type="number" min="0" max="64" step="0.5" value={Number(selectedProjectLayer.glow_radius ?? 0)} onChange={(event) => updateSelectedEffect("glow_radius", Number(event.target.value))} /></label></div></>}
          </div>
          {assistantOpen && <div className="assistant-panel"><div className="assistant-title"><span className="sparkle">✦</span><b>AI Director</b><span className="beta">AI PLAN</span></div><p>Describe your goal. AI will analyze the current composition and selected layer, then propose validated, editable changes. Nothing is applied until you review and approve the plan.</p><div className="assistant-prompt"><textarea value={prompt} onChange={(event) => setPrompt(event.target.value)} placeholder="Describe the motion design you want..." /><button type="button" onClick={() => void runAiTask()} disabled={!prompt.trim() || aiBusy} title="Send request to the selected AI provider">{aiBusy ? "…" : "↑"}</button></div>{aiResponse && <div className="ai-response"><div className="provider-settings-heading">AI EDIT PLAN <span>{aiResponse.provider_id} · {aiResponse.model_id}</span></div>{aiPreview ? <><b>{aiPreview.summary}</b><ul>{aiPreview.changes.map((change, index) => <li key={index}>{change}</li>)}</ul><div className="ai-preview-tools"><button type="button" onClick={() => void renderAiPlanPreview()} disabled={aiPreviewBusy}>{aiPreviewBusy ? "Rendering…" : "Render visual preview"}</button><span>At playhead · {previewTime.toFixed(2)}s</span></div>{aiPreviewImage && <div className="ai-preview-frame"><img src={aiPreviewImage} alt="Rendered frame of the proposed AI edit plan" /><small>Rendered from the proposed project. The current project is unchanged.</small></div>}<div className="provider-form-actions"><button type="button" onClick={applyAiPlan}>Review & apply</button><button type="button" className="provider-secondary" onClick={() => { setAiPreview(null); setAiPreviewImage(null); }}>Reject plan</button></div></> : <><p>{aiPlanError ? "Plan validation failed: " + aiPlanError : "The provider response could not be prepared as an editable plan."}</p><details><summary>Show raw AI response</summary><pre>{aiResponse.text}</pre></details></>}<small>Estimated cost: ${(aiResponse.estimated_cost_micros / 1_000_000).toFixed(6)} · {aiResponse.usage_estimated ? "some token usage was estimated" : "provider-reported token usage"}{aiResponse.billing_note ? " · " + aiResponse.billing_note : ""}</small></div>}<button type="button" className="provider-button" onClick={() => setProviderSettingsOpen((open) => !open)}>{providerSettingsOpen ? "Hide provider settings" : "Configure AI providers"} <span>{providerSettingsOpen ? "−" : "→"}</span></button>
            {providerSettingsOpen && <div className="provider-settings">
              <div className="provider-settings-heading">CONNECTED PROVIDERS <span>{aiProviders.length}</span></div>
              {aiProviders.length === 0 ? <p className="provider-empty">No providers configured yet.</p> : aiProviders.map((provider) => <div className="provider-row" key={provider.id}>
                <div className="provider-row-info"><b>{provider.display_name}</b><small>{provider.kind.replaceAll("_", " ")} · {provider.models[0]?.id ?? "No model"} · {provider.credential_configured ? "Key saved" : "No key"}</small></div>
                <button type="button" onClick={() => editProvider(provider)}>Edit</button>
                <button type="button" className="provider-remove" onClick={() => void deleteProvider(provider.id)} disabled={providerBusy}>×</button>
              </div>)}
              <div className="provider-form">
                <div className="provider-settings-heading">{aiProviders.some((item) => item.id === providerId) ? "EDIT PROVIDER" : "ADD PROVIDER"}</div>
                <label>Provider type<select value={providerKind} onChange={(event) => { const kind = event.target.value as AiProviderKind; setProviderKind(kind); if (kind === "gemini") setProviderName("Google Gemini"); else if (kind === "anthropic") setProviderName("Anthropic Claude"); else setProviderName("OpenAI-compatible"); }}><option value="gemini">Google Gemini</option><option value="anthropic">Anthropic Claude</option><option value="open_ai_compatible">OpenAI-compatible endpoint</option></select></label>
                <label>Provider ID<input value={providerId} onChange={(event) => setProviderId(event.target.value)} placeholder="e.g. gemini-main" /></label>
                <label>Display name<input value={providerName} onChange={(event) => setProviderName(event.target.value)} /></label>
                {providerKind === "open_ai_compatible" && <label>HTTPS endpoint<input value={providerEndpoint} onChange={(event) => setProviderEndpoint(event.target.value)} placeholder="https://api.example.com/v1" /></label>}
                <label>Model ID<input value={providerModel} onChange={(event) => setProviderModel(event.target.value)} placeholder="Enter the exact model ID from provider" /></label>
                <label>API key<input type="password" autoComplete="off" value={providerApiKey} onChange={(event) => setProviderApiKey(event.target.value)} placeholder={aiProviders.find((item) => item.id === providerId)?.credential_configured ? "Saved securely; leave blank to keep" : "Paste API key (stored in OS credential vault)"} /></label>
                <div className="provider-capabilities"><span>MODEL CAPABILITIES</span>{AI_CAPABILITIES.map((capability) => <label key={capability}><input type="checkbox" checked={providerCapabilities.includes(capability)} onChange={(event) => setProviderCapabilities((current) => event.target.checked ? [...current, capability] : current.filter((item) => item !== capability))} />{capability.replaceAll("_", " ")}</label>)}</div>
                <div className="provider-grid">
                  <label>Priority<input type="number" min="0" max="255" value={providerPriority} onChange={(event) => setProviderPriority(event.target.value)} /></label>
                  <label>Input USD / 1M tokens<input type="number" min="0" step="0.000001" value={providerInputPrice} onChange={(event) => setProviderInputPrice(event.target.value)} /></label>
                  <label>Output USD / 1M tokens<input type="number" min="0" step="0.000001" value={providerOutputPrice} onChange={(event) => setProviderOutputPrice(event.target.value)} /></label>
                  <label>Monthly budget USD<input type="number" min="0" step="0.01" value={providerMonthlyBudget} onChange={(event) => setProviderMonthlyBudget(event.target.value)} placeholder="0 = block paid use" /></label>
                </div>
                <label className="provider-toggle"><input type="checkbox" checked={providerPricingConfigured} onChange={(event) => setProviderPricingConfigured(event.target.checked)} />I verified the current pricing for this exact model</label>
                <label className="provider-toggle"><input type="checkbox" checked={providerEnabled} onChange={(event) => setProviderEnabled(event.target.checked)} />Enable provider</label>
                <label className="provider-toggle"><input type="checkbox" checked={providerPaidApproved} onChange={(event) => setProviderPaidApproved(event.target.checked)} />I approve paid API requests to this provider</label>
                <label className="provider-toggle"><input type="checkbox" checked={providerFallback} onChange={(event) => setProviderFallback(event.target.checked)} />Allow as automatic fallback (when permitted)</label>
                <div className="provider-form-actions"><button type="button" onClick={() => void saveProvider()} disabled={providerBusy}>Save provider</button><button type="button" className="provider-secondary" onClick={resetProviderForm}>Clear form</button></div>
                {providerMessage && <p className="provider-message">{providerMessage}</p>}
                <p className="provider-security-note">API keys are stored in the operating-system credential vault, not in project files. Requests leave this device only when you press Send. No automatic paid fallback is performed. AI plans are validated first and only modify the project after you explicitly apply them.</p>
              </div>
            </div>}</div>}
        </aside>
      </div>
      <footer className="statusbar"><span>{projectMessage || (engineStatus?.available ? `${engineStatus.name} connected · ${engineStatus.renderer} · Schema ${engineStatus.projectSchema}` : bridgeError ? "Desktop bridge unavailable · open the Tauri app to connect the engine" : "Connecting to Motion Engine Core…")}</span><span>Local-first · No cloud account required</span></footer>
    </main>
  );
}

export default App;
