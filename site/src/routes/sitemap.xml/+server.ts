import { siteUrl } from '#lib/config.ts';
import { sitemapXml } from '#lib/seo.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

export const GET: RequestHandler = () =>
	new Response(sitemapXml(siteUrl()), {
		headers: { 'content-type': 'application/xml; charset=utf-8' }
	});
