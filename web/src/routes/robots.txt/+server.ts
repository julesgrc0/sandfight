import { SITE_URL } from '#lib/config.ts';
import { robotsTxt } from '#lib/seo.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

export const GET: RequestHandler = () =>
	new Response(robotsTxt(SITE_URL), {
		headers: { 'content-type': 'text/plain; charset=utf-8' }
	});
