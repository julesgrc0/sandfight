import type { ClientInit } from '@sveltejs/kit/hooks';
import { resolve } from '$app/paths';
import { STORAGE_KEY, redirectTarget } from '#lib/i18n/lang.ts';
import { storedChoice } from '#lib/i18n/choice.ts';

export const init: ClientInit = async () => {
	const base = resolve('/[[lang=lang]]', {}).replace(/\/$/, '');
	const target = redirectTarget(location, base, storedChoice(STORAGE_KEY), navigator.languages);
	if (target === null) return;
	location.replace(target);
	await new Promise<never>(() => {});
};
