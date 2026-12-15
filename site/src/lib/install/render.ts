export const renderInstallScript = (raw: string, repo: string): string =>
	raw.replaceAll('__REPO__', repo);

export const textResponse = (body: string): Response =>
	new Response(body, { headers: { 'content-type': 'text/plain; charset=utf-8' } });
