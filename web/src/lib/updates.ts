export const UPDATE_INTERVAL_MS = 5 * 60 * 1000;

export function updateDue(lastCheck: number | null, now: number): boolean {
	return lastCheck === null || now - lastCheck >= UPDATE_INTERVAL_MS;
}

export function shouldReloadOnControllerChange(
	routeId: string | null,
	alreadyReloaded: boolean
): boolean {
	return !alreadyReloaded && routeId !== '/play';
}

type UpdateOptions = {
	routeId: () => string | null;
	onGameUpdate: () => void;
};

export function startUpdates({ routeId, onGameUpdate }: UpdateOptions): () => void {
	if (typeof navigator === 'undefined' || !('serviceWorker' in navigator)) return () => {};
	const container = navigator.serviceWorker;
	let lastCheck: number | null = null;
	let reloaded = false;
	let hadController = container.controller !== null;

	const check = async () => {
		const now = Date.now();
		if (!updateDue(lastCheck, now)) return;
		lastCheck = now;
		const registration = await container.getRegistration();
		await registration?.update().catch(() => {});
	};

	const onVisibility = () => {
		if (document.visibilityState === 'visible') void check();
	};

	const onControllerChange = () => {
		if (!hadController) {
			hadController = true;
			return;
		}
		if (shouldReloadOnControllerChange(routeId(), reloaded)) {
			reloaded = true;
			location.reload();
		} else if (routeId() === '/play') {
			onGameUpdate();
		}
	};

	container.addEventListener('controllerchange', onControllerChange);
	document.addEventListener('visibilitychange', onVisibility);
	void container.ready.then(check);

	return () => {
		container.removeEventListener('controllerchange', onControllerChange);
		document.removeEventListener('visibilitychange', onVisibility);
	};
}
