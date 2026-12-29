import { defineParams } from '@sveltejs/kit/params';
import { SOURCE_LANG, isLang } from './lib/i18n/lang.ts';

export const params = defineParams({
	lang: (value) => (isLang(value) && value !== SOURCE_LANG ? value : undefined)
});
