<script setup lang="ts">
import { RouterLink, RouterView } from "vue-router";
</script>

<template>
  <div class="layout">
    <nav class="nav">
      <RouterLink to="/servers">Servers</RouterLink>
      <RouterLink to="/logs">Logs</RouterLink>
    </nav>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.layout { display: flex; height: 100vh; font-family: system-ui, sans-serif; }
.nav { width: 160px; border-right: 1px solid #ddd; padding: 16px; display: flex; flex-direction: column; gap: 8px; }
.content { flex: 1; padding: 16px; overflow: auto; }
</style>
