<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import Languages from '@lucide/svelte/icons/languages';
	import { saveChoice, storedChoice } from './choice.ts';
	import {
		HTML_TAGS,
		LANGS,
		NATIVE_NAMES,
		STORAGE_KEY,
		detectLanguage,
		isLang,
		localizedPath,
		pageOfRoute
	} from './lang.ts';

	const t = $derived(page.data.t);
	let choice = $state('auto');

	onMount(() => {
		const stored = storedChoice(STORAGE_KEY);
		choice = isLang(stored) ? stored : 'auto';
	});

	function choose() {
		saveChoice(STORAGE_KEY, choice);
		const lang = isLang(choice) ? choice : detectLanguage(navigator.languages);
		if (lang === page.data.lang) return;
		const base = resolve('/[[lang=lang]]', {}).replace(/\/$/, '');
		const path = localizedPath(pageOfRoute(page.route.id) ?? '/', lang);
		location.assign((base + path || '/') + location.search + location.hash);
	}
</script>

<label class="select w-auto">
	<Languages class="size-5 shrink-0" />
	<span class="sr-only">{t.language.label}</span>
	<select bind:value={choice} onchange={choose}>
		<option value="auto">{t.language.auto}</option>
		{#each LANGS as lang (lang)}
			<option value={lang} lang={HTML_TAGS[lang]}>{NATIVE_NAMES[lang]}</option>
		{/each}
	</select>
</label>
