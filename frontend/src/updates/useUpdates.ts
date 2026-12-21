import { Channel, invoke } from "@tauri-apps/api/core";
import { reactive } from "vue";

interface Offer {
  version: string;
  notes: string | null;
}

export function useUpdates() {
  const state = reactive({
    offer: null as Offer | null,
    checking: false,
    deferred: false,
    installing: false,
    progress: 0,
    error: "",
  });

  async function check() {
    if (state.checking || state.installing) return;
    state.checking = true;
    state.error = "";
    state.offer = null;
    state.deferred = false;
    try {
      state.offer = await invoke<Offer | null>("check_for_update");
    } catch (error) {
      state.error = String(error);
    } finally {
      state.checking = false;
    }
  }

  function defer() {
    if (!state.installing) state.deferred = true;
  }

  async function install() {
    if (!state.offer || state.checking || state.installing) return;
    state.installing = true;
    state.progress = 0;
    state.error = "";
    try {
      const progress = new Channel<number>();
      progress.onmessage = (percent) => (state.progress = percent);
      await invoke("install_update", {
        version: state.offer.version,
        progress,
      });
    } catch (error) {
      state.error = String(error);
      state.installing = false;
    }
  }

  return { state, check, defer, install };
}

export type Updates = ReturnType<typeof useUpdates>;
