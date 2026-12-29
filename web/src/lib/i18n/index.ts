import type { Lang } from './lang.ts';
import type { Messages } from './messages/fr.ts';

export type { Messages };

const loaders: Record<Lang, () => Promise<Messages>> = {
	en: () => import('./messages/en.ts').then((file) => file.en),
	zh: () => import('./messages/zh.ts').then((file) => file.zh),
	hi: () => import('./messages/hi.ts').then((file) => file.hi),
	es: () => import('./messages/es.ts').then((file) => file.es),
	ar: () => import('./messages/ar.ts').then((file) => file.ar),
	fr: () => import('./messages/fr.ts').then((file) => file.fr),
	bn: () => import('./messages/bn.ts').then((file) => file.bn),
	pt: () => import('./messages/pt.ts').then((file) => file.pt),
	ru: () => import('./messages/ru.ts').then((file) => file.ru),
	id: () => import('./messages/id.ts').then((file) => file.id)
};

export const loadMessages = (lang: Lang): Promise<Messages> => loaders[lang]();
