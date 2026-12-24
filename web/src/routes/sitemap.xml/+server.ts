import { SITE_URL } from '#lib/config.ts';
import { sitemapXml } from '#lib/seo.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

export const GET: RequestHandler = () =>
	new Response(sitemapXml(SITE_URL), {
		headers: { 'content-type': 'application/xml; charset=utf-8' }
	});
