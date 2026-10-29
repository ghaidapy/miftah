<script lang="ts">
  // Placeholder shell for FR-0. The tabbed interface arrives in FR-1.
  import en from "./locales/en.json";
</script>

<main>
  <h1>{en.app.name}</h1>
  <p>{en.app.tagline}</p>
</main>

<style>
  main {
    display: grid;
    place-content: center;
    min-block-size: 100vb;
    font-family: "Segoe UI Variable Text", "Segoe UI", Calibri, system-ui, sans-serif;
    text-align: center;
  }
</style>
