import installSh from '#lib/install/install.sh?raw';
import { renderInstallScript, textResponse } from '#lib/install/render.ts';
import { githubRepo } from '#lib/config.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

export const GET: RequestHandler = () => textResponse(renderInstallScript(installSh, githubRepo()));
