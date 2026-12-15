<script lang="ts">
	import '../app.css';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<svelte:head>
	<link rel="icon" href="/favicon.svg" type="image/svg+xml" />
	<title>Sand Fight</title>
	<meta
		name="description"
		content="Artillerie sur terrain de sable destructible, 2 à 4 joueurs, en ligne ou contre des bots."
	/>
</svelte:head>

{@render children()}
