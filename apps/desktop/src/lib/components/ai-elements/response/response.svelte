<script lang="ts">
  import { Streamdown, type StreamdownProps } from 'streamdown-svelte';
  import githubDarkDefault from '@shikijs/themes/github-dark-default';
  import { cn } from '#lib/utils.js';

  let { content, class: className, ...restProps }: StreamdownProps = $props();

  const compact = {
    h1: { base: 'mt-5 mb-2 text-base font-semibold text-foreground' },
    h2: { base: 'mt-5 mb-2 text-base font-semibold text-foreground' },
    h3: { base: 'mt-4 mb-2 font-semibold text-foreground' },
    h4: { base: 'mt-4 mb-2 font-semibold text-foreground' },
    paragraph: { base: 'my-3 leading-relaxed text-foreground/85' },
    ul: { base: 'my-3 ml-5 list-outside list-disc whitespace-normal text-foreground/85' },
    ol: { base: 'my-3 ml-5 list-outside list-decimal whitespace-normal text-foreground/85' },
    li: { base: 'py-0.5 leading-relaxed', checkbox: 'mr-2' },
    codespan: { base: 'rounded bg-muted px-1 py-0.5 font-mono text-[0.85em] text-foreground' },
    code: {
      base: 'group/code relative my-3 flex w-full flex-col overflow-hidden rounded-md border border-border bg-muted/30 p-0',
      header: 'hidden',
      actions:
        'pointer-events-auto absolute top-1 right-1 z-10 mt-0 flex h-6 items-center opacity-0 transition-opacity group-hover/code:opacity-100',
      buttons: 'flex shrink-0 items-center gap-1 border-0 bg-transparent p-0',
      container: 'overflow-x-auto rounded-none border-0 bg-transparent p-0 text-xs',
      pre: 'm-0 overflow-x-auto rounded-none bg-transparent px-3 py-2.5 font-mono'
    }
  };
</script>

<div class={cn('w-full [&>*:first-child]:mt-0 [&>*:last-child]:mb-0', className)}>
  <Streamdown
    {content}
    baseTheme="shadcn"
    theme={compact}
    mergeTheme
    lineNumbers={false}
    shikiTheme="github-dark-default"
    shikiThemes={{ 'github-dark-default': githubDarkDefault }}
    {...restProps}
  />
</div>
