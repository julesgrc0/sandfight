import type { Handle } from '@sveltejs/kit/hooks';
import { HTML_TAGS, dirOf, langOfParam } from '#lib/i18n/lang.ts';

export const handle: Handle = ({ event, resolve }) => {
	const lang = langOfParam(event.params.lang);
	return resolve(event, {
		transformPageChunk: ({ html }) =>
			html.replace('%lang%', HTML_TAGS[lang]).replace('%dir%', dirOf(lang))
	});
};
