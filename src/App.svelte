<script lang="ts">
  import { setContext, onMount, type ComponentType } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getVersion } from "@tauri-apps/api/app";
  import { _ } from "svelte-i18n";
  import { api } from "./lib/api";
  import { isRunning, justFinished, progressFraction } from "./lib/progress";
  import Sidebar from "./components/Sidebar.svelte";
  import Header from "./components/Header.svelte";
  import WindowControls from "./components/WindowControls.svelte";
  import AboutDialog from "./components/AboutDialog.svelte";
  import Home from "./views/Home.svelte";
  import Software from "./views/Software.svelte";
  import Drivers from "./views/Drivers.svelte";
  import Kernels from "./views/Kernels.svelte";
  import Security from "./views/Security.svelte";
  import Recommended from "./views/Recommended.svelte";
  import Customization from "./views/Customization.svelte";
  import Gaming from "./views/Gaming.svelte";
  import {
    Home as HomeIcon,
    Package,
    CircuitBoard,
    Settings,
    Shield,
    Star,
    Palette,
    Gamepad2,
    ChevronRight,
    ChevronLeft,
  } from "lucide-svelte";

  $: tabs = [
    { id: "home", icon: HomeIcon, label: $_("app.tabs.home.label"), title: $_("app.tabs.home.title") },
    { id: "software", icon: Package, label: $_("app.tabs.software.label"), title: $_("app.tabs.software.title") },
    { id: "drivers", icon: CircuitBoard, label: $_("app.tabs.drivers.label"), title: $_("app.tabs.drivers.title") },
    { id: "kernels", icon: Settings, label: $_("app.tabs.kernels.label"), title: $_("app.tabs.kernels.title") },
    { id: "security", icon: Shield, label: $_("app.tabs.security.label"), title: $_("app.tabs.security.title") },
    { id: "recommended", icon: Star, label: $_("app.tabs.recommended.label"), title: $_("app.tabs.recommended.title") },
    { id: "customization", icon: Palette, label: $_("app.tabs.customization.label"), title: $_("app.tabs.customization.title") },
    { id: "gaming", icon: Gamepad2, label: $_("app.tabs.gaming.label"), title: $_("app.tabs.gaming.title") },
  ];

  const views: Record<string, ComponentType> = {
    home: Home,
    software: Software,
    drivers: Drivers,
    kernels: Kernels,
    security: Security,
    recommended: Recommended,
    customization: Customization,
    gaming: Gaming,
  };

  let active = "home";
  let appVersion = "";
  let envInfo: { desktopEnvironment: string; displayProtocol: string } | null = null;

  // With `decorations` off in tauri.conf.json (and `transparent` on) the system
  // draws no frame: the window is one card with rounded corners and the buttons
  // of the window are in the sidebar. With `decorations` on, nothing of this
  // shows, so that setting is the only switch between the two.
  let frameless = false;
  let maximized = false;

  onMount(() => {
    let unlisten: (() => void) | undefined;
    (async () => {
      try {
        appVersion = await getVersion();
      } catch { appVersion = ""; }
      try {
        envInfo = await api.invoke("get_environment_info");
      } catch { envInfo = null; }
      try {
        const win = getCurrentWindow();
        frameless = !(await win.isDecorated());
        if (frameless) {
          maximized = await win.isMaximized();
          unlisten = await win.onResized(async () => {
            maximized = await win.isMaximized();
          });
        }
      } catch { frameless = false; }
    })();
    return () => unlisten?.();
  });

  function select(id: string) {
    active = id;
    document.getElementById("main-scroll")?.scrollTo({ top: 0 });
  }

  // Lets any view (e.g. Home's quick actions) switch tabs without prop-drilling.
  setContext("navigate", select);
  setContext("openAbout", () => (aboutOpen = true));

  $: activeTab = tabs.find((t) => t.id === active)!;
  $: ActiveView = views[active];
  $: activeIndex = tabs.findIndex((t) => t.id === active);
  $: nextTab = activeIndex >= 0 && activeIndex < tabs.length - 1 ? tabs[activeIndex + 1] : null;
  $: prevTab = activeIndex > 0 ? tabs[activeIndex - 1] : null;

  // === Global keyboard shortcuts, ported from soplos-welcome 2.x ===
  // F1 -> About, Ctrl+Q -> quit, Ctrl+Tab / Ctrl+Shift+Tab -> cycle tabs.
  let aboutOpen = false;

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "F1") {
      e.preventDefault();
      aboutOpen = true;
      return;
    }
    if (!e.ctrlKey) return;
    if (e.key === "q" || e.key === "Q") {
      e.preventDefault();
      getCurrentWindow().close();
    } else if (e.code === "Tab") {
      e.preventDefault();
      const dir = e.shiftKey ? -1 : 1;
      const idx = tabs.findIndex((t) => t.id === active);
      select(tabs[(idx + dir + tabs.length) % tabs.length].id);
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

<div class="relative flex h-screen overflow-hidden bg-dark {frameless && !maximized ? 'window-card' : ''}">
  <Sidebar {tabs} {active} onSelect={select} {appVersion} {envInfo} />

  {#if frameless}
    <div class="absolute right-2 top-[5px] z-40"><WindowControls {maximized} /></div>
  {/if}

  <div class="flex-1 flex flex-col overflow-hidden min-w-0">
    {#if active !== "home"}
      <Header title={activeTab.title} {frameless}>
        <svelte:fragment slot="back">
          {#if prevTab}
            <button
              class="flex items-center gap-1 px-3 py-1.5 rounded border border-border text-text hover:bg-surface hover:text-text-bright text-[0.82rem] transition-colors"
              on:click={() => select(prevTab.id)}
            >
              <ChevronLeft size={14} />
              {prevTab.label}
            </button>
          {/if}
        </svelte:fragment>
        <svelte:fragment slot="actions">
          {#if nextTab}
            <button
              class="flex items-center gap-1 px-3 py-1.5 rounded border border-border text-text hover:bg-surface hover:text-text-bright text-[0.82rem] transition-colors"
              on:click={() => select(nextTab.id)}
            >
              {nextTab.label}
              <ChevronRight size={14} />
            </button>
          {:else}
            <button
              class="flex items-center gap-1 px-3 py-1.5 rounded border border-border text-text hover:bg-surface hover:text-text-bright text-[0.82rem] transition-colors"
              on:click={() => select("home")}
            >
              <HomeIcon size={14} />
              {$_("app.tabs.home.label")}
            </button>
          {/if}
        </svelte:fragment>
      </Header>
    {/if}
    <!-- Home has no header: the strip over it (its old top padding) holds the
         window buttons and moves the window. -->
    {#if frameless && active === "home"}
      <div class="h-7 shrink-0" data-tauri-drag-region></div>
    {/if}
    <div id="main-scroll" class="content-scroll flex-1 overflow-y-auto p-7 {frameless && active === 'home' ? 'pt-0' : ''}">
      <svelte:component this={ActiveView} />
    </div>

    <div class="h-1.5 bg-surface-2 overflow-hidden shrink-0" class:invisible={!$isRunning && !$justFinished}>
      <!-- Only there while a job runs: a hidden animation still redraws the window. -->
      {#if $isRunning || $justFinished}
        {#if $justFinished || $progressFraction !== null}
          <div class="h-full bg-primary transition-[width]" style="width: {$justFinished ? 100 : ($progressFraction ?? 0) * 100}%"></div>
        {:else}
          <div class="h-full w-1/3 bg-primary progress-fill"></div>
        {/if}
      {/if}
    </div>
  </div>

  {#if aboutOpen}
    <AboutDialog onClose={() => (aboutOpen = false)} />
  {/if}
</div>

<style>
  .progress-fill {
    position: relative;
    -webkit-animation: progress-slide 1.2s cubic-bezier(0.4, 0, 0.2, 1) infinite;
    animation: progress-slide 1.2s cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }

  @-webkit-keyframes progress-slide {
    0% {
      left: -35%;
      width: 35%;
    }
    50% {
      width: 50%;
    }
    100% {
      left: 100%;
      width: 35%;
    }
  }

  @keyframes progress-slide {
    0% {
      left: -35%;
      width: 35%;
    }
    50% {
      width: 50%;
    }
    100% {
      left: 100%;
      width: 35%;
    }
  }
</style>
