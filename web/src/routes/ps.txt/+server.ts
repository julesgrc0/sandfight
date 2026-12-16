import installPs1 from '#lib/install/install.ps1?raw';
import { renderInstallScript, textResponse } from '#lib/install/render.ts';
import { githubRepo } from '#lib/config.ts';
import type { RequestHandler } from './$types';

export const prerender = true;

export const GET: RequestHandler = () => textResponse(renderInstallScript(installPs1, githubRepo()));
