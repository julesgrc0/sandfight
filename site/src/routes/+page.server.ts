import { githubRepo } from '#lib/config.ts';
import { fetchDownloads } from '#lib/install/downloads.ts';
import { GITHUB_TOKEN } from '$app/env/private';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ fetch }) => ({
	downloads: await fetchDownloads(githubRepo(), GITHUB_TOKEN, fetch)
});
