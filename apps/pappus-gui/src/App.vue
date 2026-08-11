<script setup lang="ts">
import { onMounted } from "vue";
import { RouterLink, RouterView } from "vue-router";
import { useAppStore } from "./stores/app";

const store = useAppStore();
onMounted(() => store.load());
</script>

<template>
  <div class="layout">
    <aside class="side">
      <div class="brand">Pappus</div>
      <nav class="nav">
        <RouterLink to="/servers">Servers</RouterLink>
        <RouterLink to="/logs">Logs</RouterLink>
      </nav>
      <div class="status">
        <label>
          <input
            type="checkbox"
            :checked="store.proxy_enabled"
            @change="store.toggleProxy(($event.target as HTMLInputElement).checked)"
          />
          Proxy {{ store.proxy_enabled ? "ON" : "OFF" }}
        </label>
        <div>Mode: {{ store.mode }}</div>
        <div>Backend: {{ store.backend_status }}</div>
      </div>
    </aside>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.layout { display: flex; height: 100vh; font-family: system-ui, sans-serif; }
.side { width: 180px; border-right: 1px solid #ddd; padding: 16px; display: flex; flex-direction: column; gap: 12px; }
.nav { display: flex; flex-direction: column; gap: 8px; }
.status { margin-top: auto; font-size: 12px; color: #555; display: flex; flex-direction: column; gap: 4px; }
.content { flex: 1; padding: 16px; overflow: auto; }
</style>
