import { ref } from "vue";

export type TaskDetailView = "sidebar" | "modal" | "fullscreen";

const storageKey = "launchpad.taskDetailView";

function savedView(): TaskDetailView {
  try {
    const view = localStorage.getItem(storageKey);
    if (view === "modal" || view === "fullscreen") return view;
  } catch (error) {
    console.warn("Could not read the task view preference.", error);
  }
  return "sidebar";
}

export function useTaskDetailView() {
  const view = ref(savedView());

  function selectView(next: TaskDetailView) {
    view.value = next;
    try {
      localStorage.setItem(storageKey, next);
    } catch (error) {
      console.warn("Could not save the task view preference.", error);
    }
  }

  return { view, selectView };
}
