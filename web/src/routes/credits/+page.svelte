<script lang="ts">
	import { resolve } from '$app/paths';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import { creditSections } from '#lib/credits.ts';
</script>

<main class="mx-auto flex min-h-dvh max-w-4xl flex-col gap-8 pl-[max(1rem,env(safe-area-inset-left))] pr-[max(1rem,env(safe-area-inset-right))] pt-10 pb-[max(2.5rem,env(safe-area-inset-bottom))]">
	<header class="flex flex-col gap-4">
		<a class="btn btn-secondary pixel-shadow w-fit" href={resolve('/')}>
			<ArrowLeft />
			Accueil
		</a>
		<h1 class="text-4xl font-bold tracking-wider text-primary sm:text-6xl">Crédits</h1>
		<p class="max-w-prose text-lg">
			Sand Fight repose sur des ressources libres. Merci à leurs auteurs et à leurs contributeurs.
		</p>
	</header>

	{#each creditSections as section (section.id)}
		<section class="card border-2 border-base-300 bg-base-200 pixel-shadow" id={section.id}>
			<div class="card-body gap-4 p-5 sm:p-8">
				<h2 class="card-title text-2xl text-secondary">{section.title}</h2>
				<p class="break-words">{section.intro}</p>
				{#if section.entries.length > 0}
					<ul class="flex flex-col gap-3 sm:hidden">
						{#each section.entries as entry (entry.name)}
							<li class="flex flex-col gap-1 border-2 border-base-300 bg-base-100 p-3">
								<a class="link link-hover inline-flex items-center gap-2 font-bold break-words" href={entry.url}>
									{entry.name}
									<ExternalLink class="size-4 shrink-0" />
								</a>
								<span class="badge badge-accent h-auto w-fit py-1 text-left">{entry.license}</span>
								<span class="break-words">{entry.description}</span>
							</li>
						{/each}
					</ul>
					<div class="hidden overflow-x-auto sm:block">
						<table class="table">
							<thead>
								<tr>
									<th>Nom</th>
									<th>Licence</th>
									<th>Usage</th>
								</tr>
							</thead>
							<tbody>
								{#each section.entries as entry (entry.name)}
									<tr>
										<td class="break-words">
											<a class="link link-hover inline-flex items-center gap-2" href={entry.url}>
												{entry.name}
												<ExternalLink class="size-4 shrink-0" />
											</a>
										</td>
										<td><span class="badge badge-accent whitespace-nowrap">{entry.license}</span></td>
										<td class="break-words">{entry.description}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			</div>
		</section>
	{/each}
</main>
