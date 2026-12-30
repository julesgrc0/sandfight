import { langOfParam } from '#lib/i18n/lang.ts';
import { loadMessages } from '#lib/i18n/index.ts';
import type { LayoutLoad } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

export const load: LayoutLoad = async ({ params }) => {
	const lang = langOfParam(params.lang);
	return { lang, t: await loadMessages(lang) };
};
